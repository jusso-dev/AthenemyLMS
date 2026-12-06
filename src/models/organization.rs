use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Course, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrganizationRole {
    Owner,
    Admin,
    Instructor,
    Member,
}

impl OrganizationRole {
    pub fn can_manage_organization(self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }

    pub fn can_manage_courses(self) -> bool {
        matches!(self, Self::Owner | Self::Admin | Self::Instructor)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum InvitationStatus {
    Pending,
    Accepted,
    Revoked,
    Expired,
}

#[model]
pub struct Organization {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub support_email: Option<String>,
    #[default]
    pub enrollment_emails_enabled: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub memberships: HasMany<OrganizationMembership>,
    #[has_many]
    pub courses: HasMany<Course>,
}

#[model]
pub struct OrganizationMembership {
    pub id: i64,
    pub organization_id: i64,
    pub user_id: i64,
    #[default]
    pub role: OrganizationRole,
    pub custom_role_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl OrganizationMembership {
    pub async fn find_for(organization_id: i64, user_id: i64) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::organization_id.eq(organization_id) & Self::user_id.eq(user_id))
            .first()
            .await
    }

    pub async fn can_manage_courses(organization_id: i64, user_id: i64) -> laravel::Result<bool> {
        Ok(Self::find_for(organization_id, user_id)
            .await?
            .is_some_and(|membership| membership.role.can_manage_courses()))
    }

    pub async fn can_manage_organization(organization_id: i64, user_id: i64) -> laravel::Result<bool> {
        Ok(Self::find_for(organization_id, user_id)
            .await?
            .is_some_and(|membership| membership.role.can_manage_organization()))
    }
}

#[model]
pub struct OrganizationInvitation {
    pub id: i64,
    pub organization_id: i64,
    pub email: String,
    #[default]
    pub role: OrganizationRole,
    #[serde(skip)]
    pub token: String,
    #[default]
    pub status: InvitationStatus,
    pub invited_by_id: i64,
    pub expires_at: Timestamp,
    pub accepted_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
}

#[model]
pub struct OrganizationAsset {
    pub id: i64,
    pub organization_id: i64,
    pub uploaded_by_id: i64,
    #[default]
    pub kind: String,
    pub storage_key: String,
    pub url: String,
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: Option<i64>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub alt_text: Option<String>,
    pub caption: Option<String>,
    #[default]
    pub tags: serde_json::Value,
    pub usage_notes: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct CustomOrganizationRole {
    pub id: i64,
    pub organization_id: i64,
    pub name: String,
    pub description: Option<String>,
    #[default]
    pub capabilities: serde_json::Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "organization_privacy_settings")]
pub struct OrganizationPrivacySettings {
    pub id: i64,
    pub organization_id: i64,
    #[default]
    pub allow_public_catalog: bool,
    #[default]
    pub allow_public_certificates: bool,
    #[default]
    pub require_mfa_for_admins: bool,
    pub data_retention_days: Option<i32>,
    #[default]
    pub export_training_records_enabled: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct AuditLog {
    pub id: i64,
    pub organization_id: Option<i64>,
    pub actor_id: Option<i64>,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<String>,
    #[default]
    pub severity: String,
    pub metadata: Option<serde_json::Value>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    #[default]
    pub created_at: Timestamp,

    #[belongs_to(foreign_key = "actor_id")]
    pub actor: BelongsTo<Option<User>>,
}

#[factory(Organization)]
pub struct OrganizationFactory;

impl OrganizationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Organization> {
        create!(Organization {
            name: fake.company(),
            slug: fake.unique().slug(),
        })
    }
}

pub struct OrganizationPolicy;

#[policy]
impl OrganizationPolicy {
    /// Owners, admins and site admins manage an organisation; non-members get a 404.
    pub async fn manage(user: &User, organization: &Organization) -> laravel::Result<Access> {
        if user.is_admin() {
            return Ok(Access::allow());
        }

        Ok(
            match OrganizationMembership::find_for(organization.id, user.id).await? {
                Some(membership) if membership.role.can_manage_organization() => Access::allow(),
                Some(_) => Access::deny("Only organisation owners and admins can do that."),
                None => Access::deny_as_not_found(),
            },
        )
    }
}
