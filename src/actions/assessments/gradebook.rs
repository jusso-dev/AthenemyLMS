use std::collections::HashMap;

use laravel::db;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use super::scoring;
use crate::models::{
    Assessment, AssessmentSubmission, AssessmentType, Course, Enrollment, EnrollmentStatus, SubmissionStatus,
};
use crate::support::progress;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Weighting {
    #[default]
    Equal,
    Points,
}

#[derive(Serialize)]
pub struct Column {
    pub id: i64,
    pub title: String,
    pub kind: AssessmentType,
    pub points: i64,
    pub passing_score: i32,
    pub required: bool,
}

#[derive(Clone, Serialize)]
pub struct Cell {
    pub score: Option<i32>,
    pub passed: bool,
    pub pending: bool,
    pub attempts: usize,
}

#[derive(Serialize)]
pub struct Row {
    pub user_id: i64,
    pub name: String,
    pub email: String,
    pub completion: u8,
    pub cells: Vec<Cell>,
    pub overall: Option<i32>,
}

#[derive(Serialize)]
pub struct Gradebook {
    pub columns: Vec<Column>,
    pub rows: Vec<Row>,
}

/// Learners × graded assessments with each learner's effective grade and overall course grade.
pub async fn for_course(course: &Course, weighting: Weighting, only_user: Option<i64>) -> laravel::Result<Gradebook> {
    let assessments = graded_assessments(course.id).await?;
    let points = assessment_points(&assessments).await?;

    let mut enrollments = Enrollment::query()
        .filter(Enrollment::course_id.eq(course.id))
        .filter(Enrollment::status.is_in([EnrollmentStatus::Active, EnrollmentStatus::Completed]))
        .filter(Enrollment::role.eq("student"));
    if let Some(user_id) = only_user {
        enrollments = enrollments.filter(Enrollment::user_id.eq(user_id));
    }
    let enrollments = enrollments.with(Enrollment::user).get().await?;

    let submissions = AssessmentSubmission::query()
        .filter(AssessmentSubmission::assessment_id.is_in(assessments.keys()))
        .filter(AssessmentSubmission::user_id.is_in(enrollments.iter().map(|e| e.user_id).collect::<Vec<_>>()))
        .order_by(AssessmentSubmission::attempt_number.asc())
        .get()
        .await?;
    let mut by_learner: HashMap<(i64, i64), Vec<&AssessmentSubmission>> = HashMap::new();
    for submission in &submissions {
        by_learner
            .entry((submission.user_id, submission.assessment_id))
            .or_default()
            .push(submission);
    }

    let columns: Vec<Column> = assessments
        .iter()
        .map(|assessment| Column {
            id: assessment.id,
            title: assessment.title.clone(),
            kind: assessment.kind,
            points: points.get(&assessment.id).copied().unwrap_or(0),
            passing_score: assessment.passing_score,
            required: assessment.required_for_completion,
        })
        .collect();

    let mut rows = Vec::with_capacity(enrollments.len());
    for enrollment in &enrollments {
        let cells: Vec<Cell> = assessments
            .iter()
            .map(|assessment| {
                let attempts = by_learner
                    .get(&(enrollment.user_id, assessment.id))
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                cell(assessment, attempts)
            })
            .collect();

        rows.push(Row {
            user_id: enrollment.user_id,
            name: enrollment.user.name.clone(),
            email: enrollment.user.email.clone(),
            completion: progress::percent_complete(enrollment.user_id, course.id).await?,
            overall: overall(&columns, &cells, weighting),
            cells,
        });
    }
    rows.sort_by_key(|row| row.name.to_lowercase());

    Ok(Gradebook { columns, rows })
}

pub fn to_csv(gradebook: &Gradebook) -> String {
    let mut header = vec![
        "Learner".to_owned(),
        "Email".to_owned(),
        "Lesson completion %".to_owned(),
    ];
    header.extend(gradebook.columns.iter().map(|column| column.title.clone()));
    header.push("Course grade %".to_owned());

    let mut lines = vec![csv_line(&header)];
    for row in &gradebook.rows {
        let mut fields = vec![row.name.clone(), row.email.clone(), row.completion.to_string()];
        fields.extend(row.cells.iter().map(|cell| match (cell.score, cell.pending) {
            (Some(score), _) => score.to_string(),
            (None, true) => "pending".to_owned(),
            (None, false) => String::new(),
        }));
        fields.push(row.overall.map(|grade| grade.to_string()).unwrap_or_default());
        lines.push(csv_line(&fields));
    }

    lines.join("\r\n") + "\r\n"
}

fn cell(assessment: &Assessment, attempts: &[&AssessmentSubmission]) -> Cell {
    let graded: Vec<&AssessmentSubmission> = attempts
        .iter()
        .copied()
        .filter(|submission| submission.status != SubmissionStatus::Submitted)
        .collect();
    let scores: Vec<i32> = graded.iter().map(|submission| submission.score).collect();
    let score = scoring::effective_score(assessment.grading_method, &scores);

    Cell {
        score,
        passed: graded.iter().any(|submission| submission.passed),
        pending: attempts
            .iter()
            .any(|submission| submission.status == SubmissionStatus::Submitted),
        attempts: attempts.len(),
    }
}

/// Missing grades count as zero so the overall grade reflects the whole course, not just the
/// work handed in so far...
fn overall(columns: &[Column], cells: &[Cell], weighting: Weighting) -> Option<i32> {
    if columns.is_empty() || cells.iter().all(|cell| cell.score.is_none()) {
        return None;
    }

    let (mut earned, mut weight) = (0_i64, 0_i64);
    for (column, cell) in columns.iter().zip(cells) {
        let w = match weighting {
            Weighting::Equal => 1,
            Weighting::Points => column.points.max(1),
        };
        earned += i64::from(cell.score.unwrap_or(0)) * w;
        weight += w;
    }

    Some(((earned + weight / 2) / weight) as i32)
}

async fn graded_assessments(course_id: i64) -> laravel::Result<Vec<Assessment>> {
    Assessment::query()
        .filter(Assessment::course_id.eq(course_id))
        .filter(Assessment::kind.ne(AssessmentType::Survey))
        .order_by(Assessment::position.asc())
        .order_by(Assessment::id.asc())
        .get()
        .await
}

async fn assessment_points(assessments: &[Assessment]) -> laravel::Result<HashMap<i64, i64>> {
    let ids: Vec<i64> = assessments.keys();
    let mut points = HashMap::new();
    if ids.is_empty() {
        return Ok(points);
    }

    for row in db::query!(
        "SELECT assessment_id, SUM(points)::bigint AS points FROM (
            SELECT assessment_id, points FROM assessment_questions WHERE assessment_id IN ({...ids})
            UNION ALL
            SELECT assessment_id, points FROM rubric_criteria WHERE assessment_id IN ({...ids})
         ) items GROUP BY assessment_id"
    )
    .select()
    .await?
    {
        points.insert(row.try_get("assessment_id")?, row.try_get("points")?);
    }

    Ok(points)
}

fn csv_line(fields: &[String]) -> String {
    fields
        .iter()
        .map(|field| {
            let field = if field.starts_with(['=', '+', '-', '@']) {
                format!("'{field}")
            } else {
                field.clone()
            };
            if field.contains([',', '"', '\n', '\r']) {
                format!("\"{}\"", field.replace('"', "\"\""))
            } else {
                field
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}
