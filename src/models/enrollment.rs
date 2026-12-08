use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Course, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EnrollmentStatus {
    Active,
    Completed,
    Suspended,
    Refunded,
    Cancelled,
}

impl EnrollmentStatus {
    pub fn grants_access(self) -> bool {
        matches!(self, Self::Active | Self::Completed)
    }
}

#[model]
pub struct Enrollment {
    pub id: i64,
    pub user_id: i64,
    pub course_id: i64,
    #[default]
    pub status: EnrollmentStatus,
    #[default]
    pub method: String,
    #[default]
    pub role: String,
    pub due_at: Option<Timestamp>,
    pub completed_at: Option<Timestamp>,
    pub last_accessed_at: Option<Timestamp>,
    pub confirmation_sent_at: Option<Timestamp>,
    pub progress_reset_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub course: BelongsTo<Course>,
}

impl Enrollment {
    pub async fn find_for(user_id: i64, course_id: i64) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::user_id.eq(user_id) & Self::course_id.eq(course_id))
            .first()
            .await
    }

    pub async fn has_access(user_id: i64, course_id: i64) -> laravel::Result<bool> {
        Ok(Self::find_for(user_id, course_id)
            .await?
            .is_some_and(|enrollment| enrollment.status.grants_access()))
    }
}

#[model]
pub struct Certificate {
    pub id: i64,
    pub certificate_number: String,
    pub user_id: i64,
    pub course_id: i64,
    #[default]
    pub issued_at: Timestamp,
    pub revoked_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub course: BelongsTo<Course>,
}
