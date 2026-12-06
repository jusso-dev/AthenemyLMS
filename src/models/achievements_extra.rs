use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[model(table = "badge_classes")]
pub struct BadgeClass {
    pub id: i64,
    pub uuid: String,
    pub organization_id: Option<i64>,
    pub course_id: Option<i64>,
    pub name: String,
    pub description: String,
    pub criteria_narrative: Option<String>,
    #[default]
    pub criteria: Value,
    #[default]
    pub aggregation: String,
    #[serde(skip)]
    pub image_path: Option<String>,
    pub image_type: Option<String>,
    pub expiry_days: Option<i32>,
    #[default]
    pub status: String,
    pub created_by_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl BadgeClass {
    pub fn is_site(&self) -> bool {
        self.organization_id.is_none() && self.course_id.is_none()
    }

    pub fn is_active(&self) -> bool {
        self.status == "active"
    }

    pub fn scope(&self) -> &'static str {
        match (self.course_id, self.organization_id) {
            (Some(_), _) => "course",
            (None, Some(_)) => "organization",
            (None, None) => "site",
        }
    }
}

#[model(table = "badge_awards", route_key = "uuid")]
pub struct BadgeAward {
    pub id: i64,
    pub uuid: String,
    pub badge_class_id: i64,
    pub user_id: i64,
    pub method: String,
    pub reason: Option<String>,
    #[serde(skip)]
    pub recipient_salt: String,
    #[serde(skip)]
    pub recipient_hash: String,
    pub awarded_by_id: Option<i64>,
    pub issued_at: Timestamp,
    pub expires_at: Option<Timestamp>,
    pub revoked_at: Option<Timestamp>,
    pub revoked_by_id: Option<i64>,
    pub revocation_reason: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl BadgeAward {
    pub fn is_revoked(&self) -> bool {
        self.revoked_at.is_some()
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|expires| expires <= laravel::now().timestamp())
    }

    pub fn state(&self) -> &'static str {
        if self.is_revoked() {
            "revoked"
        } else if self.is_expired() {
            "expired"
        } else {
            "valid"
        }
    }
}

/// One rung of a proficiency scale, lowest first.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ScaleLevel {
    pub value: i32,
    pub name: String,
    pub proficient: bool,
}

#[model(table = "proficiency_scales")]
pub struct ProficiencyScale {
    pub id: i64,
    pub organization_id: Option<i64>,
    pub name: String,
    #[default]
    pub levels: Value,
    pub default_rating: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ProficiencyScale {
    pub fn scale_levels(&self) -> Vec<ScaleLevel> {
        serde_json::from_value(self.levels.clone()).unwrap_or_default()
    }

    pub fn level(&self, value: i32) -> Option<ScaleLevel> {
        self.scale_levels().into_iter().find(|level| level.value == value)
    }

    pub fn is_proficient(&self, value: i32) -> bool {
        self.level(value).is_some_and(|level| level.proficient)
    }
}

#[model(table = "competency_frameworks")]
pub struct CompetencyFramework {
    pub id: i64,
    pub organization_id: i64,
    pub scale_id: i64,
    pub name: String,
    pub id_number: String,
    pub description: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "competencies")]
pub struct Competency {
    pub id: i64,
    pub framework_id: i64,
    pub parent_id: Option<i64>,
    pub short_name: String,
    pub id_number: String,
    pub description: Option<String>,
    #[default]
    pub complete_when_children_proficient: bool,
    #[default]
    pub position: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "course_competencies")]
pub struct CourseCompetency {
    pub id: i64,
    pub course_id: i64,
    pub competency_id: i64,
    #[default]
    pub rule_outcome: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "activity_competencies")]
pub struct ActivityCompetency {
    pub id: i64,
    pub course_id: i64,
    pub competency_id: i64,
    pub assessment_id: Option<i64>,
    pub lesson_id: Option<i64>,
    #[default]
    pub rule_outcome: String,
    pub min_score: Option<i32>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "user_competencies")]
pub struct UserCompetency {
    pub id: i64,
    pub user_id: i64,
    pub competency_id: i64,
    pub rating: Option<i32>,
    #[default]
    pub proficient: bool,
    pub rated_by_id: Option<i64>,
    pub rated_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "competency_evidence")]
pub struct CompetencyEvidence {
    pub id: i64,
    pub user_id: i64,
    pub competency_id: i64,
    pub kind: String,
    pub course_id: Option<i64>,
    pub assessment_id: Option<i64>,
    pub lesson_id: Option<i64>,
    pub rating: Option<i32>,
    pub note: Option<String>,
    pub actor_id: Option<i64>,
    pub idempotency_key: Option<String>,
    #[default]
    pub created_at: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PlanStatus {
    Draft,
    InReview,
    Active,
    Complete,
}

impl PlanStatus {
    /// Moves a manager may make; completion also happens automatically once every competency is proficient.
    pub fn can_become(self, next: PlanStatus) -> bool {
        use PlanStatus::*;
        matches!(
            (self, next),
            (Draft, InReview)
                | (InReview, Draft)
                | (Draft | InReview, Active)
                | (Active, Complete)
                | (Complete, Active)
                | (Active, Draft)
        )
    }
}

#[model(table = "learning_plan_templates")]
pub struct LearningPlanTemplate {
    pub id: i64,
    pub organization_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub due_at: Option<Timestamp>,
    pub created_by_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "learning_plan_template_competencies")]
pub struct LearningPlanTemplateCompetency {
    pub id: i64,
    pub template_id: i64,
    pub competency_id: i64,
    #[default]
    pub position: i32,
}

#[model(table = "learning_plan_template_cohorts")]
pub struct LearningPlanTemplateCohort {
    pub id: i64,
    pub template_id: i64,
    pub cohort_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "learning_plans")]
pub struct LearningPlan {
    pub id: i64,
    pub organization_id: i64,
    pub user_id: i64,
    pub template_id: Option<i64>,
    pub name: String,
    pub description: Option<String>,
    #[default]
    pub status: PlanStatus,
    pub due_at: Option<Timestamp>,
    pub review_requested_at: Option<Timestamp>,
    pub reviewer_id: Option<i64>,
    pub completed_at: Option<Timestamp>,
    pub created_by_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "learning_plan_competencies")]
pub struct LearningPlanCompetency {
    pub id: i64,
    pub plan_id: i64,
    pub competency_id: i64,
    #[default]
    pub position: i32,
}

#[model(table = "learning_plan_comments")]
pub struct LearningPlanComment {
    pub id: i64,
    pub plan_id: i64,
    pub author_id: i64,
    pub body: String,
    #[default]
    pub created_at: Timestamp,
}
