use laravel::model::{BelongsTo, HasMany, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::Organization;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PortalStatus {
    Draft,
    Published,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PortalPageType {
    Home,
    Catalog,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PortalBlockType {
    Hero,
    FeaturedCourses,
    CourseCatalog,
    RichText,
    Image,
    ImageText,
    Faq,
    Cta,
    Testimonials,
    LoginSignup,
}

#[model]
pub struct OrganizationPortal {
    pub id: i64,
    pub organization_id: i64,
    #[default]
    pub status: PortalStatus,
    pub logo_url: Option<String>,
    #[default]
    pub primary_color: String,
    #[default]
    pub accent_color: String,
    #[default]
    pub font_family: String,
    #[default]
    pub button_style: String,
    #[default]
    pub theme_mode: String,
    #[default]
    pub nav_links: Value,
    #[default]
    pub footer_links: Value,
    pub published_theme: Option<Value>,
    pub custom_domain: Option<String>,
    pub published_at: Option<Timestamp>,
    #[default]
    pub include_instructor_courses: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
    #[has_many(foreign_key = "portal_id")]
    pub pages: HasMany<PortalPage>,
}

impl OrganizationPortal {
    pub fn is_published(&self) -> bool {
        self.status == PortalStatus::Published
    }
}

#[model]
pub struct PortalPage {
    pub id: i64,
    pub portal_id: i64,
    #[serde(rename = "type")]
    #[column("type")]
    pub kind: PortalPageType,
    pub slug: String,
    pub title: String,
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    #[default]
    pub status: PortalStatus,
    pub published_title: Option<String>,
    pub published_seo_title: Option<String>,
    pub published_seo_description: Option<String>,
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many(foreign_key = "page_id")]
    pub blocks: HasMany<PortalBlock>,
}

#[model]
pub struct PortalBlock {
    pub id: i64,
    pub page_id: i64,
    #[serde(rename = "type")]
    #[column("type")]
    pub kind: PortalBlockType,
    #[default]
    pub position: i32,
    #[default]
    pub config: Value,
    pub published_config: Option<Value>,
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
