//! Versioned course backups: a ZIP with `manifest.json`, `course.json`, optional `userdata.json`
//! and the course's stored files under `files/`. Restores go into a new course or merge into an
//! existing one, matching users across instances by email. Moodle `.mbz` archives import on a
//! best-effort basis (see `moodle.rs`).

use std::collections::HashMap;
use std::io::{Read, Seek, Write};

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::actions::authoring::{self, media};
use crate::actions::events::{self, NewEvent};
use crate::models::{
    Assessment, AssessmentQuestion, AssessmentSubmission, AssessmentType, Course, CourseBackup, CourseSection,
    CourseStatus, Enrollment, EnrollmentStatus, FeedbackMode, GradingMethod, Lesson, LessonProgress, LessonResource,
    QuestionType, SubmissionStatus, User,
};
use crate::support::storage::private;

pub mod moodle;

pub const FORMAT: &str = "athenemy.backup";
pub const VERSION: u32 = 1;
const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_FILE_BYTES: u64 = 100 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub version: u32,
    pub created_at: String,
    pub source: String,
    pub includes_user_data: bool,
    #[serde(default)]
    pub counts: HashMap<String, usize>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct CourseData {
    pub title: String,
    pub slug: String,
    pub short_name: Option<String>,
    pub subtitle: Option<String>,
    pub description: Option<String>,
    #[serde(default)]
    pub price_cents: i32,
    #[serde(default = "usd")]
    pub currency: String,
    #[serde(default = "beginner")]
    pub level: String,
    #[serde(default = "topics")]
    pub format: String,
    #[serde(default)]
    pub duration_minutes: i32,
    #[serde(default = "yes")]
    pub certificates_enabled: bool,
    #[serde(default)]
    pub sections: Vec<SectionData>,
    #[serde(default)]
    pub assessments: Vec<AssessmentData>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SectionData {
    pub key: String,
    pub title: String,
    pub summary: Option<String>,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub lessons: Vec<LessonData>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct LessonData {
    pub key: String,
    pub title: String,
    pub slug: String,
    pub content: Option<String>,
    pub video_url: Option<String>,
    #[serde(default)]
    pub duration_minutes: i32,
    #[serde(default)]
    pub preview: bool,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub resources: Vec<ResourceData>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ResourceData {
    pub title: String,
    pub file_url: Option<String>,
    /// Path inside the archive's `files/` folder, for files stored by Athenemy.
    pub file: Option<String>,
    pub file_type: Option<String>,
    pub file_size: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AssessmentData {
    pub key: String,
    pub section_key: Option<String>,
    pub title: String,
    pub description: Option<String>,
    #[serde(rename = "type", default = "quiz")]
    pub kind: AssessmentType,
    #[serde(default)]
    pub passing_score: i32,
    #[serde(default)]
    pub required_for_completion: bool,
    pub max_attempts: Option<i32>,
    pub time_limit_minutes: Option<i32>,
    #[serde(default)]
    pub questions: Vec<QuestionData>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct QuestionData {
    #[serde(rename = "type")]
    pub kind: QuestionType,
    pub prompt: String,
    #[serde(default)]
    pub options: Value,
    #[serde(default)]
    pub correct_answers: Value,
    pub explanation: Option<String>,
    #[serde(default = "one")]
    pub points: i32,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct UserData {
    #[serde(default)]
    pub users: Vec<UserRecord>,
    #[serde(default)]
    pub enrollments: Vec<EnrollmentRecord>,
    #[serde(default)]
    pub progress: Vec<ProgressRecord>,
    #[serde(default)]
    pub submissions: Vec<SubmissionRecord>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UserRecord {
    pub email: String,
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EnrollmentRecord {
    pub email: String,
    pub status: EnrollmentStatus,
    pub role: String,
    pub completed_at: Option<Timestamp>,
    pub created_at: Timestamp,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProgressRecord {
    pub email: String,
    pub lesson_key: String,
    pub completed_at: Option<Timestamp>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SubmissionRecord {
    pub email: String,
    pub assessment_key: String,
    pub attempt_number: i32,
    pub score: i32,
    pub passed: bool,
    pub status: SubmissionStatus,
    pub answers: Value,
    pub response_text: Option<String>,
    pub feedback: Option<String>,
    pub graded_at: Option<Timestamp>,
    pub created_at: Timestamp,
}

/// What a restore did, shown to the teacher afterwards.
#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub course_id: Option<i64>,
    pub course_slug: Option<String>,
    pub sections: usize,
    pub lessons: usize,
    pub assessments: usize,
    pub files: usize,
    pub users_matched: usize,
    pub users_created: usize,
    pub enrollments: usize,
    pub submissions: usize,
    pub skipped: Vec<String>,
}

pub enum Target {
    NewCourse { organization_id: Option<i64> },
    Merge(Box<Course>),
}

/// Runs a queued backup or restore job.
pub async fn process(mut backup: CourseBackup) -> laravel::Result<()> {
    update!(backup { status: "running" }).await?;

    match backup.kind.as_str() {
        "backup" => {
            let course = Course::find_or_fail(backup.course_id.ok_or_else(|| laravel::abort(422))?).await?;
            let path = format!(
                "backups/{}-{}.zip",
                course.slug,
                laravel::str::random(12).to_lowercase()
            );
            let (bytes, counts) = build(&course, backup.include_user_data).await?;
            storage::disk(&private())?.put(&path, bytes.clone()).await?;
            update!(backup {
                status: "completed",
                storage_path: Some(path),
                size_bytes: Some(bytes.len() as i64),
                report: json!(counts),
            })
            .await?;
            events::record(NewEvent {
                kind: "course.backup_created",
                organization_id: course.organization_id,
                user_id: Some(backup.user_id),
                course_id: Some(course.id),
                payload: json!({ "backup_id": backup.id, "include_user_data": backup.include_user_data }),
                idempotency_key: Some(format!("course.backup_created:{}", backup.id)),
            })
            .await?;
        }
        "restore" | "moodle" => {
            let path = backup.storage_path.clone().ok_or_else(|| laravel::abort(422))?;
            let bytes = storage::disk(&private())?
                .get_with_limit(&path, MAX_ARCHIVE_BYTES)
                .await?;
            let actor = User::find_or_fail(backup.user_id).await?;
            let target = match backup.course_id {
                Some(id) => Target::Merge(Box::new(Course::find_or_fail(id).await?)),
                None => Target::NewCourse {
                    organization_id: backup.report["organization_id"].as_i64(),
                },
            };
            let report = if backup.kind == "moodle" {
                moodle::import(&bytes, &actor, target).await?
            } else {
                restore(&bytes, &actor, target, backup.include_user_data).await?
            };
            let _ = storage::disk(&private())?.delete(&path).await;
            update!(backup {
                status: "completed",
                storage_path: None::<String>,
                course_id: report.course_id,
                report: json!(report),
            })
            .await?;
            if let Some(course_id) = report.course_id {
                let course = Course::find_or_fail(course_id).await?;
                events::record(NewEvent {
                    kind: "course.restored",
                    organization_id: course.organization_id,
                    user_id: Some(actor.id),
                    course_id: Some(course.id),
                    payload: json!({ "backup_id": backup.id, "source": backup.kind }),
                    idempotency_key: Some(format!("course.restored:{}", backup.id)),
                })
                .await?;
            }
        }
        _ => laravel::abort!(422),
    }

    Ok(())
}

/// Builds the backup archive in memory.
pub async fn build(course: &Course, include_user_data: bool) -> laravel::Result<(Vec<u8>, HashMap<String, usize>)> {
    let sections = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .order_by(CourseSection::position)
        .order_by(CourseSection::id)
        .with(
            CourseSection::lessons
                .query(|lessons| lessons.order_by(Lesson::position).order_by(Lesson::id))
                .with(Lesson::resources),
        )
        .get()
        .await?;
    let assessments = Assessment::query()
        .filter(Assessment::course_id.eq(course.id))
        .order_by(Assessment::position)
        .order_by(Assessment::id)
        .with(Assessment::questions)
        .get()
        .await?;

    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut section_data = Vec::new();
    for section in &sections {
        let mut lessons = Vec::new();
        for lesson in &section.lessons {
            let mut resources = Vec::new();
            for resource in &lesson.resources {
                let mut data = ResourceData {
                    title: resource.title.clone(),
                    file_url: None,
                    file: None,
                    file_type: resource.file_type.clone(),
                    file_size: resource.file_size,
                };
                match &resource.file_key {
                    Some(key) => match media::disk()?.get_with_limit(key, MAX_FILE_BYTES).await {
                        Ok(bytes) => {
                            let name = format!("files/r{}-{}", resource.id, file_name(key));
                            files.push((name.clone(), bytes.to_vec()));
                            data.file = Some(name.trim_start_matches("files/").to_owned());
                        }
                        Err(_) => data.file_url = Some(resource.file_url.clone()),
                    },
                    None => data.file_url = Some(resource.file_url.clone()),
                }
                resources.push(data);
            }
            lessons.push(LessonData {
                key: format!("l{}", lesson.id),
                title: lesson.title.clone(),
                slug: lesson.slug.clone(),
                content: lesson.content.clone(),
                video_url: lesson.video_url.clone(),
                duration_minutes: lesson.duration_minutes,
                preview: lesson.preview,
                visible: lesson.visible,
                resources,
            });
        }
        section_data.push(SectionData {
            key: format!("s{}", section.id),
            title: section.title.clone(),
            summary: section.summary.clone(),
            visible: section.visible,
            lessons,
        });
    }

    let assessment_data: Vec<AssessmentData> = assessments
        .iter()
        .map(|assessment| AssessmentData {
            key: format!("a{}", assessment.id),
            section_key: assessment.section_id.map(|id| format!("s{id}")),
            title: assessment.title.clone(),
            description: assessment.description.clone(),
            kind: assessment.kind,
            passing_score: assessment.passing_score,
            required_for_completion: assessment.required_for_completion,
            max_attempts: assessment.max_attempts,
            time_limit_minutes: assessment.time_limit_minutes,
            questions: assessment
                .questions
                .iter()
                .map(|question| QuestionData {
                    kind: question.kind,
                    prompt: question.prompt.clone(),
                    options: question.options.clone(),
                    correct_answers: question.correct_answers.clone(),
                    explanation: question.explanation.clone(),
                    points: question.points,
                })
                .collect(),
        })
        .collect();

    let data = CourseData {
        title: course.title.clone(),
        slug: course.slug.clone(),
        short_name: course.short_name.clone(),
        subtitle: course.subtitle.clone(),
        description: course.description.clone(),
        price_cents: course.price_cents,
        currency: course.currency.clone(),
        level: course.level.clone(),
        format: course.format.clone(),
        duration_minutes: course.duration_minutes,
        certificates_enabled: course.certificates_enabled,
        sections: section_data,
        assessments: assessment_data,
    };

    let user_data = if include_user_data {
        Some(collect_user_data(course, &sections, &assessments).await?)
    } else {
        None
    };

    let mut counts = HashMap::new();
    counts.insert("sections".into(), data.sections.len());
    counts.insert(
        "lessons".into(),
        data.sections.iter().map(|section| section.lessons.len()).sum(),
    );
    counts.insert("assessments".into(), data.assessments.len());
    counts.insert("files".into(), files.len());
    if let Some(user_data) = &user_data {
        counts.insert("enrollments".into(), user_data.enrollments.len());
        counts.insert("submissions".into(), user_data.submissions.len());
    }
    let manifest = Manifest {
        format: FORMAT.into(),
        version: VERSION,
        created_at: laravel::now().timestamp().to_string(),
        source: laravel::config().app.url.clone(),
        includes_user_data: user_data.is_some(),
        counts: counts.clone(),
    };

    let bytes = laravel::task::spawn_blocking(move || -> Result<Vec<u8>, String> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        let mut add = |name: &str, contents: &[u8]| -> Result<(), String> {
            zip.start_file(name, options).map_err(|error| error.to_string())?;
            zip.write_all(contents).map_err(|error| error.to_string())
        };
        add(
            "manifest.json",
            serde_json::to_string_pretty(&manifest)
                .map_err(|e| e.to_string())?
                .as_bytes(),
        )?;
        add(
            "course.json",
            serde_json::to_string_pretty(&data)
                .map_err(|e| e.to_string())?
                .as_bytes(),
        )?;
        if let Some(user_data) = &user_data {
            add(
                "userdata.json",
                serde_json::to_string_pretty(user_data)
                    .map_err(|e| e.to_string())?
                    .as_bytes(),
            )?;
        }
        for (name, contents) in &files {
            add(name, contents)?;
        }
        Ok(zip.finish().map_err(|error| error.to_string())?.into_inner())
    })
    .await?
    .map_err(laravel::Error::msg)?;

    Ok((bytes, counts))
}

async fn collect_user_data(
    course: &Course,
    sections: &[CourseSection],
    assessments: &[Assessment],
) -> laravel::Result<UserData> {
    let enrollments = Enrollment::query()
        .filter(Enrollment::course_id.eq(course.id))
        .with(Enrollment::user)
        .order_by(Enrollment::id)
        .get()
        .await?;
    let mut emails: HashMap<i64, String> = HashMap::new();
    let mut data = UserData::default();
    for enrollment in &enrollments {
        emails.insert(enrollment.user_id, enrollment.user.email.clone());
        data.users.push(UserRecord {
            email: enrollment.user.email.clone(),
            name: enrollment.user.name.clone(),
        });
        data.enrollments.push(EnrollmentRecord {
            email: enrollment.user.email.clone(),
            status: enrollment.status,
            role: enrollment.role.clone(),
            completed_at: enrollment.completed_at,
            created_at: enrollment.created_at,
        });
    }

    let lesson_ids: Vec<i64> = sections
        .iter()
        .flat_map(|section| section.lessons.iter().map(|lesson| lesson.id))
        .collect();
    for progress in LessonProgress::query()
        .filter(LessonProgress::lesson_id.is_in(lesson_ids))
        .filter(LessonProgress::user_id.is_in(emails.keys().copied().collect::<Vec<_>>()))
        .get()
        .await?
    {
        data.progress.push(ProgressRecord {
            email: emails[&progress.user_id].clone(),
            lesson_key: format!("l{}", progress.lesson_id),
            completed_at: progress.completed_at,
        });
    }

    let assessment_ids: Vec<i64> = assessments.iter().map(|assessment| assessment.id).collect();
    for submission in AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.is_in(assessment_ids))
        .filter(AssessmentSubmission::is_preview.eq(false))
        .order_by(AssessmentSubmission::id)
        .get()
        .await?
    {
        let Some(email) = emails.get(&submission.user_id) else {
            continue;
        };
        data.submissions.push(SubmissionRecord {
            email: email.clone(),
            assessment_key: format!("a{}", submission.assessment_id),
            attempt_number: submission.attempt_number,
            score: submission.score,
            passed: submission.passed,
            status: submission.status,
            answers: submission.answers.clone(),
            response_text: submission.response_text.clone(),
            feedback: submission.feedback.clone(),
            graded_at: submission.graded_at,
            created_at: submission.created_at,
        });
    }

    Ok(data)
}

/// Reads an Athenemy backup and restores it; `with_user_data` also restores learner records.
pub async fn restore(bytes: &[u8], actor: &User, target: Target, with_user_data: bool) -> laravel::Result<Report> {
    let archive = read_archive(bytes.to_vec()).await?;
    let manifest: Manifest = serde_json::from_slice(
        archive
            .get("manifest.json")
            .ok_or_else(|| invalid("manifest.json is missing"))?,
    )
    .map_err(|_| invalid("manifest.json is unreadable"))?;
    if manifest.format != FORMAT {
        return Err(invalid("this isn't an Athenemy course backup"));
    }
    if manifest.version > VERSION {
        return Err(invalid(&format!(
            "this backup was made by a newer Athenemy (format v{}); this instance reads up to v{VERSION}",
            manifest.version
        )));
    }
    let data: CourseData = serde_json::from_slice(
        archive
            .get("course.json")
            .ok_or_else(|| invalid("course.json is missing"))?,
    )
    .map_err(|error| invalid(&format!("course.json is unreadable: {error}")))?;
    let user_data: Option<UserData> = match (with_user_data, archive.get("userdata.json")) {
        (true, Some(bytes)) => Some(serde_json::from_slice(bytes).map_err(|_| invalid("userdata.json is unreadable"))?),
        _ => None,
    };

    apply(data, user_data, &archive, actor, target).await
}

/// Writes a parsed course (from either format) into the database.
pub async fn apply(
    data: CourseData,
    user_data: Option<UserData>,
    files: &HashMap<String, Vec<u8>>,
    actor: &User,
    target: Target,
) -> laravel::Result<Report> {
    let mut report = Report::default();
    let course = match target {
        Target::Merge(course) => *course,
        Target::NewCourse { organization_id } => {
            let title: String = data.title.trim().chars().take(255).collect();
            let slug = authoring::unique_course_slug(&authoring::slugify(&data.slug, "course")).await?;
            let short_name = match &data.short_name {
                Some(short_name)
                    if !Course::query()
                        .filter(Course::short_name.eq(short_name.as_str()))
                        .exists()
                        .await? =>
                {
                    Some(short_name.clone())
                }
                _ => None,
            };
            create!(Course {
                instructor_id: actor.id,
                organization_id,
                title: if title.chars().count() < 3 {
                    "Restored course".to_owned()
                } else {
                    title
                },
                short_name,
                slug,
                subtitle: data.subtitle.clone(),
                description: data.description.clone(),
                price_cents: data.price_cents.max(0),
                currency: data.currency.to_ascii_lowercase(),
                level: data.level.clone(),
                format: data.format.clone(),
                duration_minutes: data.duration_minutes.max(0),
                certificates_enabled: data.certificates_enabled,
                status: CourseStatus::Draft,
            })
            .await?
        }
    };
    report.course_id = Some(course.id);
    report.course_slug = Some(course.slug.clone());

    let base_position = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .count()
        .await? as i32;
    let mut section_ids: HashMap<String, i64> = HashMap::new();
    let mut lesson_ids: HashMap<String, i64> = HashMap::new();

    for (index, section) in data.sections.iter().enumerate() {
        let created = create!(CourseSection {
            course_id: course.id,
            title: truncate(&section.title),
            summary: section.summary.clone(),
            visible: section.visible,
            position: base_position + index as i32,
        })
        .await?;
        section_ids.insert(section.key.clone(), created.id);
        report.sections += 1;

        for (position, lesson) in section.lessons.iter().enumerate() {
            let slug =
                authoring::unique_lesson_slug(created.id, &authoring::slugify(&lesson.slug, "lesson"), None).await?;
            let video_url = lesson
                .video_url
                .as_deref()
                .filter(|url| url.starts_with("https://") || url.starts_with("http://"));
            let video_provider = video_url.and_then(media::video_provider);
            let created_lesson = create!(Lesson {
                section_id: created.id,
                title: truncate(&lesson.title),
                slug,
                content: lesson.content.clone(),
                video_url: video_provider.and(video_url),
                video_provider,
                duration_minutes: lesson.duration_minutes.max(0),
                preview: lesson.preview,
                visible: lesson.visible,
                position: position as i32,
            })
            .await?;
            lesson_ids.insert(lesson.key.clone(), created_lesson.id);
            report.lessons += 1;

            for resource in &lesson.resources {
                restore_resource(&course, &created_lesson, resource, files, &mut report).await?;
            }
        }
    }

    let mut assessment_ids: HashMap<String, i64> = HashMap::new();
    for (position, assessment) in data.assessments.iter().enumerate() {
        let created = create!(Assessment {
            course_id: course.id,
            section_id: assessment
                .section_key
                .as_ref()
                .and_then(|key| section_ids.get(key).copied()),
            title: truncate(&assessment.title),
            description: assessment.description.clone(),
            kind: assessment.kind,
            passing_score: assessment.passing_score.clamp(0, 100),
            required_for_completion: assessment.required_for_completion,
            max_attempts: assessment.max_attempts,
            time_limit_minutes: assessment.time_limit_minutes,
            feedback_mode: FeedbackMode::Immediate,
            grading_method: GradingMethod::Highest,
            position: position as i32,
        })
        .await?;
        for (position, question) in assessment.questions.iter().enumerate() {
            create!(AssessmentQuestion {
                assessment_id: created.id,
                kind: question.kind,
                prompt: question.prompt.clone(),
                options: question.options.clone(),
                correct_answers: question.correct_answers.clone(),
                explanation: question.explanation.clone(),
                points: question.points.max(0),
                position: position as i32,
            })
            .await?;
        }
        assessment_ids.insert(assessment.key.clone(), created.id);
        report.assessments += 1;
    }

    if let Some(user_data) = user_data {
        restore_user_data(&course, user_data, &lesson_ids, &assessment_ids, &mut report).await?;
    }

    Ok(report)
}

async fn restore_resource(
    course: &Course,
    lesson: &Lesson,
    resource: &ResourceData,
    files: &HashMap<String, Vec<u8>>,
    report: &mut Report,
) -> laravel::Result<()> {
    if let Some(name) = &resource.file {
        let Some(contents) = files.get(&format!("files/{name}")) else {
            report.skipped.push(format!(
                "Resource \"{}\": its file is missing from the archive.",
                resource.title
            ));
            return Ok(());
        };
        let key = format!(
            "courses/{}/resources/{}-{}",
            course.id,
            laravel::str::random(12).to_lowercase(),
            file_name(name)
        );
        media::disk()?.put(&key, contents.clone()).await?;
        let mut created = create!(LessonResource {
            lesson_id: lesson.id,
            title: truncate(&resource.title),
            file_url: "",
            file_key: Some(key),
            file_type: resource.file_type.clone(),
            file_size: Some(contents.len() as i64),
        })
        .await?;
        let file_url = format!("/learn/{}/lessons/{}/resources/{}", course.slug, lesson.id, created.id);
        update!(created { file_url }).await?;
        report.files += 1;
        return Ok(());
    }

    match resource
        .file_url
        .as_deref()
        .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
    {
        Some(url) => {
            create!(LessonResource {
                lesson_id: lesson.id,
                title: truncate(&resource.title),
                file_url: url,
                file_type: resource.file_type.clone().or(Some("link".into())),
                file_size: resource.file_size,
            })
            .await?;
        }
        None => report
            .skipped
            .push(format!("Resource \"{}\": no file or safe link.", resource.title)),
    }

    Ok(())
}

async fn restore_user_data(
    course: &Course,
    data: UserData,
    lesson_ids: &HashMap<String, i64>,
    assessment_ids: &HashMap<String, i64>,
    report: &mut Report,
) -> laravel::Result<()> {
    let mut users: HashMap<String, i64> = HashMap::new();
    for record in &data.users {
        let email = record.email.trim().to_lowercase();
        let user = match User::query().filter(User::email.eq(&email)).first().await? {
            Some(user) => {
                report.users_matched += 1;
                user
            }
            None => {
                report.users_created += 1;
                create!(User {
                    name: record.name.trim(),
                    email: &email,
                    password: laravel::str::password(32).as_str(),
                })
                .await?
            }
        };
        users.insert(email, user.id);
    }

    for record in &data.enrollments {
        let Some(&user_id) = users.get(&record.email.trim().to_lowercase()) else {
            continue;
        };
        if Enrollment::find_for(user_id, course.id).await?.is_some() {
            continue;
        }
        let created_at = record.created_at;
        let enrollment = create!(Enrollment {
            user_id,
            course_id: course.id,
            status: record.status,
            role: record.role.as_str(),
            method: "restore",
            completed_at: record.completed_at,
        })
        .await?;
        let id = enrollment.id;
        db::query!("UPDATE enrollments SET created_at = {created_at} WHERE id = {id}")
            .update()
            .await?;
        report.enrollments += 1;
    }

    for record in &data.progress {
        let (Some(&user_id), Some(&lesson_id)) = (
            users.get(&record.email.trim().to_lowercase()),
            lesson_ids.get(&record.lesson_key),
        ) else {
            continue;
        };
        let completed_at = record.completed_at;
        let now = laravel::now().timestamp();
        db::query!(
            "INSERT INTO lesson_progress (user_id, lesson_id, completed_at, last_seen_at)
             VALUES ({user_id}, {lesson_id}, {completed_at}, {now})
             ON CONFLICT (user_id, lesson_id) DO NOTHING"
        )
        .insert()
        .await?;
    }

    for record in &data.submissions {
        let (Some(&user_id), Some(&assessment_id)) = (
            users.get(&record.email.trim().to_lowercase()),
            assessment_ids.get(&record.assessment_key),
        ) else {
            continue;
        };
        create!(AssessmentSubmission {
            assessment_id,
            user_id,
            attempt_number: record.attempt_number,
            answers: record.answers.clone(),
            response_text: record.response_text.clone(),
            score: record.score,
            passed: record.passed,
            status: record.status,
            feedback: record.feedback.clone(),
            graded_at: record.graded_at,
        })
        .await?;
        report.submissions += 1;
    }

    Ok(())
}

/// Reads every entry of a ZIP into memory (bounded), rejecting unsafe paths.
pub async fn read_archive(bytes: Vec<u8>) -> laravel::Result<HashMap<String, Vec<u8>>> {
    laravel::task::spawn_blocking(move || read_zip(std::io::Cursor::new(bytes)))
        .await?
        .map_err(|message| invalid(&message))
}

fn read_zip<R: Read + Seek>(reader: R) -> Result<HashMap<String, Vec<u8>>, String> {
    let mut zip = zip::ZipArchive::new(reader).map_err(|_| "the file isn't a readable ZIP archive".to_owned())?;
    let mut entries = HashMap::new();
    let mut total: u64 = 0;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|error| error.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let Some(name) = entry
            .enclosed_name()
            .map(|path| path.to_string_lossy().replace('\\', "/"))
        else {
            return Err("the archive contains an unsafe path".into());
        };
        total += entry.size();
        if entry.size() > MAX_FILE_BYTES || total > MAX_ARCHIVE_BYTES {
            return Err("the archive is too large to restore".into());
        }
        let mut contents = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut contents).map_err(|error| error.to_string())?;
        entries.insert(name, contents);
    }
    Ok(entries)
}

pub fn invalid(message: &str) -> laravel::Error {
    laravel::validation::InvalidInput::new()
        .with("file", format!("This backup can't be restored: {message}."))
        .into()
}

fn file_name(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or("file");
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '-'
            }
        })
        .collect();
    cleaned
        .chars()
        .rev()
        .take(80)
        .collect::<String>()
        .chars()
        .rev()
        .collect()
}

fn truncate(text: &str) -> String {
    let text: String = text.trim().chars().take(255).collect();
    if text.is_empty() { "Untitled".to_owned() } else { text }
}

fn usd() -> String {
    "usd".into()
}

fn beginner() -> String {
    "Beginner".into()
}

fn topics() -> String {
    "topics".into()
}

fn yes() -> bool {
    true
}

fn quiz() -> AssessmentType {
    AssessmentType::Quiz
}

fn one() -> i32 {
    1
}
