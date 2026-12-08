use std::io::Write;

use app::actions::backups::{self, Target, moodle};
use app::models::{
    Assessment, AssessmentQuestion, AssessmentSubmission, Course, CourseBackup, CourseSection, Enrollment, Lesson,
    LessonProgress, LessonResource, QuestionType, SubmissionStatus, User,
};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

struct Fixture {
    teacher: User,
    learner: User,
    course: Course,
}

async fn fixture() -> laravel::Result<Fixture> {
    let teacher = User::factory().instructor().create().await?;
    let learner = create!(User::factory() { email: "learner@example.com" }).await?;
    let course =
        create!(Course::factory().published() { instructor: &teacher, title: "Statistics 101", short_name: "STAT101" })
            .await?;
    let section = create!(CourseSection::factory() { course: &course, title: "Week 1" }).await?;
    let lesson =
        create!(Lesson::factory() { section: &section, title: "Means", content: "The **mean** is..." }).await?;
    create!(LessonResource {
        lesson_id: lesson.id,
        title: "Formula sheet",
        file_url: "https://cdn.example.com/formulas.pdf",
        file_type: "application/pdf",
    })
    .await?;
    let quiz = create!(Assessment {
        course_id: course.id,
        section_id: section.id,
        title: "Quiz 1",
        passing_score: 60
    })
    .await?;
    create!(AssessmentQuestion {
        assessment_id: quiz.id,
        kind: QuestionType::TrueFalse,
        prompt: "The mean is robust to outliers.",
        options: json!(["True", "False"]),
        correct_answers: json!([1]),
        points: 1,
    })
    .await?;
    create!(Enrollment {
        user_id: learner.id,
        course_id: course.id
    })
    .await?;
    create!(LessonProgress {
        user_id: learner.id,
        lesson_id: lesson.id,
        completed_at: laravel::now()
    })
    .await?;
    create!(AssessmentSubmission {
        assessment_id: quiz.id,
        user_id: learner.id,
        attempt_number: 1,
        score: 100,
        passed: true,
        status: SubmissionStatus::Graded,
    })
    .await?;

    Ok(Fixture {
        teacher,
        learner,
        course,
    })
}

#[laravel::test]
async fn backups_are_only_for_course_managers(app: Application) -> laravel::Result<()> {
    let f = fixture().await?;

    app.get(format!("/dashboard/courses/{}/backups", f.course.slug))
        .acting_as(&f.learner)
        .await
        .assert_not_found();
    app.post(format!("/dashboard/courses/{}/backups", f.course.slug))
        .acting_as(&f.learner)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_backup_restores_into_a_new_course_with_user_data(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let f = fixture().await?;

    app.post(format!("/dashboard/courses/{}/backups", f.course.slug))
        .acting_as(&f.teacher)
        .form([("include_user_data", "1")])
        .await
        .assert_redirect();
    let backup = CourseBackup::query()
        .filter(CourseBackup::kind.eq("backup"))
        .first()
        .await?
        .unwrap();
    assert_eq!(backup.status, "completed");
    assert_eq!(backup.report["submissions"], 1);

    app.get(format!("/dashboard/backups/{}/download", backup.id))
        .acting_as(&f.teacher)
        .await
        .assert_ok()
        .assert_download(&backup.filename);
    let archive = storage::disk("local")?
        .get(&backup.storage_path.clone().unwrap())
        .await?
        .to_vec();
    let files = backups::read_archive(archive.clone()).await?;
    let manifest: serde_json::Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    assert_eq!(manifest["format"], "athenemy.backup");
    assert_eq!(manifest["version"], 1);
    assert!(files.contains_key("userdata.json"));

    app.get(format!("/dashboard/backups/{}/download", backup.id))
        .acting_as(&f.learner)
        .await
        .assert_not_found();

    app.post("/dashboard/restores")
        .acting_as(&f.teacher)
        .form([("target", "new"), ("include_user_data", "1")])
        .attach("file", Attachment::from_data(archive, "stat101.athenemy-backup.zip"))
        .await
        .assert_redirect();

    let restore = CourseBackup::query()
        .filter(CourseBackup::kind.eq("restore"))
        .first()
        .await?
        .unwrap();
    assert_eq!(restore.status, "completed", "restore failed: {:?}", restore.error);
    let restored = Course::find_or_fail(restore.course_id.unwrap()).await?;
    assert_ne!(restored.id, f.course.id);
    assert_eq!(restored.title, "Statistics 101");
    assert!(!restored.is_published(), "restores land as drafts");

    let section = CourseSection::query()
        .filter(CourseSection::course_id.eq(restored.id))
        .first()
        .await?
        .unwrap();
    let lesson = Lesson::query()
        .filter(Lesson::section_id.eq(section.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(lesson.content.as_deref(), Some("The **mean** is..."));
    assert!(
        LessonResource::query()
            .filter(LessonResource::lesson_id.eq(lesson.id))
            .exists()
            .await?
    );
    let quiz = Assessment::query()
        .filter(Assessment::course_id.eq(restored.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(quiz.section_id, Some(section.id));
    assert_eq!(
        AssessmentQuestion::query()
            .filter(AssessmentQuestion::assessment_id.eq(quiz.id))
            .count()
            .await?,
        1
    );

    assert!(
        Enrollment::has_access(f.learner.id, restored.id).await?,
        "the learner was matched by email"
    );
    assert!(
        LessonProgress::query()
            .filter(LessonProgress::lesson_id.eq(lesson.id) & LessonProgress::user_id.eq(f.learner.id))
            .exists()
            .await?
    );
    let submission = AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.eq(quiz.id))
        .first()
        .await?
        .unwrap();
    assert_eq!((submission.user_id, submission.score), (f.learner.id, 100));
    assert_eq!(restore.report["users_matched"], 1);

    Ok(())
}

#[laravel::test]
async fn restores_can_merge_into_an_existing_course_without_user_data(_app: Application) -> laravel::Result<()> {
    let f = fixture().await?;
    let (archive, _) = backups::build(&f.course, true).await?;
    let target = create!(Course::factory() { instructor: &f.teacher, title: "Existing course" }).await?;
    create!(CourseSection::factory() { course: &target, title: "Already here" }).await?;

    let report = backups::restore(&archive, &f.teacher, Target::Merge(Box::new(target.clone())), false).await?;
    assert_eq!(report.course_id, Some(target.id));

    let sections: Vec<String> = CourseSection::query()
        .filter(CourseSection::course_id.eq(target.id))
        .order_by(CourseSection::position)
        .pluck(CourseSection::title)
        .await?;
    assert_eq!(sections, ["Already here", "Week 1"]);
    assert!(
        !Enrollment::query()
            .filter(Enrollment::course_id.eq(target.id))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn backups_from_newer_versions_and_junk_files_are_rejected(_app: Application) -> laravel::Result<()> {
    let teacher = User::factory().instructor().create().await?;
    let future = zip_of(&[
        ("manifest.json", json!({ "format": "athenemy.backup", "version": 99, "created_at": "", "source": "", "includes_user_data": false }).to_string()),
        ("course.json", "{}".into()),
    ]);
    let error = backups::restore(&future, &teacher, Target::NewCourse { organization_id: None }, false)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("newer Athenemy") || format!("{error:?}").contains("newer Athenemy"));

    assert!(
        backups::restore(
            b"not a zip",
            &teacher,
            Target::NewCourse { organization_id: None },
            false
        )
        .await
        .is_err()
    );

    Ok(())
}

#[laravel::test]
async fn moodle_backups_import_structure_and_report_what_was_skipped(_app: Application) -> laravel::Result<()> {
    let teacher = User::factory().instructor().create().await?;
    let mbz = moodle_backup();

    let report = moodle::import(&mbz, &teacher, Target::NewCourse { organization_id: None }).await?;
    let course = Course::find_or_fail(report.course_id.unwrap()).await?;
    assert_eq!(course.title, "Intro to Chemistry");
    assert_eq!(course.short_name.as_deref(), Some("CHEM1"));

    let sections: Vec<String> = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .order_by(CourseSection::position)
        .pluck(CourseSection::title)
        .await?;
    assert_eq!(sections, ["General", "Atoms"]);

    let lesson = Lesson::query()
        .filter(Lesson::title.eq("What is an atom?"))
        .first()
        .await?
        .unwrap();
    assert!(lesson.content.unwrap().contains("**smallest**"));

    let quiz = Assessment::query()
        .filter(Assessment::course_id.eq(course.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(quiz.title, "Atoms quiz");
    let questions = AssessmentQuestion::query()
        .filter(AssessmentQuestion::assessment_id.eq(quiz.id))
        .get()
        .await?;
    assert_eq!(questions.len(), 2);
    assert!(
        questions
            .iter()
            .any(|question| question.kind == QuestionType::MultipleChoice)
    );
    assert!(
        questions
            .iter()
            .any(|question| question.kind == QuestionType::TrueFalse)
    );

    assert!(
        report
            .skipped
            .iter()
            .any(|note| note.starts_with("forum \"Class forum\""))
    );
    assert!(
        report
            .skipped
            .iter()
            .any(|note| note.contains("calculated question skipped"))
    );

    Ok(())
}

fn zip_of(entries: &[(&str, String)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, contents) in entries {
        zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(contents.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// A minimal Moodle 4 backup: two sections, a page, a quiz with three questions (one unsupported)
/// and a forum (unsupported), gzipped as Moodle does.
fn moodle_backup() -> Vec<u8> {
    let files: Vec<(&str, String)> = vec![
        ("moodle_backup.xml", r#"<?xml version="1.0" encoding="UTF-8"?>
<moodle_backup><information>
  <original_course_fullname>Intro to Chemistry</original_course_fullname>
  <original_course_shortname>CHEM1</original_course_shortname>
  <include_files>1</include_files>
  <contents>
    <activities>
      <activity><moduleid>11</moduleid><sectionid>2</sectionid><modulename>page</modulename><title>What is an atom?</title><directory>activities/page_11</directory></activity>
      <activity><moduleid>12</moduleid><sectionid>2</sectionid><modulename>quiz</modulename><title>Atoms quiz</title><directory>activities/quiz_12</directory></activity>
      <activity><moduleid>13</moduleid><sectionid>1</sectionid><modulename>forum</modulename><title>Class forum</title><directory>activities/forum_13</directory></activity>
    </activities>
    <sections>
      <section><sectionid>1</sectionid><title>1</title><directory>sections/section_1</directory></section>
      <section><sectionid>2</sectionid><title>2</title><directory>sections/section_2</directory></section>
    </sections>
    <course><courseid>5</courseid><title>CHEM1</title><directory>course</directory></course>
  </contents>
</information></moodle_backup>"#.into()),
        ("course/course.xml", "<course id=\"5\"><shortname>CHEM1</shortname><fullname>Intro to Chemistry</fullname><summary>&lt;p&gt;Matter and its properties.&lt;/p&gt;</summary></course>".into()),
        ("sections/section_1/section.xml", "<section id=\"1\"><number>0</number><name>$@NULL@$</name><summary></summary><visible>1</visible></section>".into()),
        ("sections/section_2/section.xml", "<section id=\"2\"><number>1</number><name>Atoms</name><summary>&lt;p&gt;All about atoms&lt;/p&gt;</summary><visible>1</visible></section>".into()),
        ("activities/page_11/page.xml", "<activity id=\"1\" moduleid=\"11\" modulename=\"page\" contextid=\"40\"><page id=\"1\"><name>What is an atom?</name><intro></intro><content>&lt;p&gt;The &lt;strong&gt;smallest&lt;/strong&gt; unit of matter.&lt;/p&gt;</content></page></activity>".into()),
        ("activities/forum_13/forum.xml", "<activity id=\"3\" moduleid=\"13\" modulename=\"forum\" contextid=\"42\"><forum id=\"3\"><name>Class forum</name></forum></activity>".into()),
        ("activities/quiz_12/quiz.xml", r#"<activity id="2" moduleid="12" modulename="quiz" contextid="41"><quiz id="2">
  <name>Atoms quiz</name><intro>&lt;p&gt;Check your understanding&lt;/p&gt;</intro><timelimit>600</timelimit><attempts>2</attempts>
  <question_instances>
    <question_instance id="1"><slot>1</slot><questionid>101</questionid></question_instance>
    <question_instance id="2"><slot>2</slot><questionid>102</questionid></question_instance>
    <question_instance id="3"><slot>3</slot><questionid>103</questionid></question_instance>
  </question_instances>
</quiz></activity>"#.into()),
        ("questions.xml", r#"<question_categories><question_category id="1"><questions>
  <question id="101"><qtype>multichoice</qtype><questiontext>&lt;p&gt;Which particle is negative?&lt;/p&gt;</questiontext>
    <plugin_qtype_multichoice_question><answers>
      <answer id="1"><answertext>Electron</answertext><fraction>1.0000000</fraction></answer>
      <answer id="2"><answertext>Proton</answertext><fraction>0.0000000</fraction></answer>
    </answers><multichoice id="1"><single>1</single></multichoice></plugin_qtype_multichoice_question></question>
  <question id="102"><qtype>truefalse</qtype><questiontext>Atoms are mostly empty space.</questiontext>
    <plugin_qtype_truefalse_question><answers>
      <answer id="3"><answertext>True</answertext><fraction>1.0000000</fraction></answer>
      <answer id="4"><answertext>False</answertext><fraction>0.0000000</fraction></answer>
    </answers></plugin_qtype_truefalse_question></question>
  <question id="103"><qtype>calculated</qtype><questiontext>Compute {a} + {b}</questiontext></question>
</questions></question_category></question_categories>"#.into()),
        ("files.xml", "<files></files>".into()),
    ];

    let mut tarball = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
    for (name, contents) in &files {
        let mut header = tar::Header::new_gnu();
        header.set_size(contents.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tarball.append_data(&mut header, name, contents.as_bytes()).unwrap();
    }
    tarball.into_inner().unwrap().finish().unwrap()
}
