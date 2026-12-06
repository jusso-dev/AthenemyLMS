use laravel::model::model;
use laravel::time::Timestamp;

/// A weighted group of graded items in a course's gradebook, such as "Quizzes 40%".
#[model]
pub struct GradeCategory {
    pub id: i64,
    pub course_id: i64,
    pub name: String,
    #[default]
    pub weight: i32,
    #[default]
    pub position: i32,
    #[default]
    pub aggregation: crate::models::Aggregation,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// One boundary of a course's letter grade scale: scores at or above `min_score` earn `letter`.
#[model]
pub struct GradeLetter {
    pub id: i64,
    pub course_id: i64,
    pub letter: String,
    pub min_score: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
