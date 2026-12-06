use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{CourseStatus, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RedemptionStatus {
    Pending,
    Confirmed,
    Released,
}

/// A coupon use held for one checkout: `pending` while payment is in flight, then `confirmed`
/// when it settles or `released` when the checkout fails, is cancelled, or expires.
#[model]
pub struct CouponRedemption {
    pub id: i64,
    pub coupon_id: i64,
    pub payment_id: i64,
    pub user_id: i64,
    #[default]
    pub status: RedemptionStatus,
    pub expires_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Affiliate {
    pub id: i64,
    pub organization_id: i64,
    pub name: String,
    pub email: Option<String>,
    pub code: String,
    #[default]
    pub commission_percent: i32,
    #[default]
    pub active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Affiliate {
    pub fn commission_for(&self, amount_cents: i32) -> i32 {
        amount_cents.max(0) * self.commission_percent.clamp(0, 100) / 100
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BillingInterval {
    Month,
    Year,
}

impl BillingInterval {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Month => "month",
            Self::Year => "year",
        }
    }
}

#[model]
pub struct SubscriptionPlan {
    pub id: i64,
    pub organization_id: i64,
    pub title: String,
    pub slug: String,
    pub description: Option<String>,
    #[default]
    pub price_cents: i32,
    #[default]
    pub currency: String,
    #[default]
    pub interval: BillingInterval,
    #[default]
    pub all_courses: bool,
    #[default]
    pub status: CourseStatus,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl SubscriptionPlan {
    pub fn is_published(&self) -> bool {
        self.status == CourseStatus::Published
    }
}

#[model]
pub struct SubscriptionPlanCourse {
    pub id: i64,
    pub subscription_plan_id: i64,
    pub course_id: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionStatus {
    Incomplete,
    IncompleteExpired,
    Trialing,
    Active,
    PastDue,
    Unpaid,
    Paused,
    Canceled,
}

impl SubscriptionStatus {
    pub fn grants_access(self) -> bool {
        matches!(self, Self::Active | Self::Trialing)
    }

    /// Maps Stripe's subscription status; unknown values never grant access.
    pub fn from_stripe(status: &str) -> Self {
        match status {
            "active" => Self::Active,
            "trialing" => Self::Trialing,
            "past_due" => Self::PastDue,
            "unpaid" => Self::Unpaid,
            "paused" => Self::Paused,
            "canceled" => Self::Canceled,
            "incomplete_expired" => Self::IncompleteExpired,
            _ => Self::Incomplete,
        }
    }
}

#[model]
pub struct Subscription {
    pub id: i64,
    pub user_id: i64,
    pub subscription_plan_id: i64,
    #[default]
    pub status: SubscriptionStatus,
    pub stripe_session_id: Option<String>,
    pub stripe_subscription_id: Option<String>,
    pub current_period_end: Option<Timestamp>,
    #[default]
    pub cancel_at_period_end: bool,
    pub canceled_at: Option<Timestamp>,
    #[default]
    pub stripe_event_created: i64,
    pub affiliate_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub subscription_plan: BelongsTo<SubscriptionPlan>,
}

/// Per-course checkout funnel: an optional add-on offered at checkout (order bump) and an
/// optional one-click offer shown after purchase (upsell).
#[model]
pub struct CourseFunnel {
    pub id: i64,
    pub course_id: i64,
    pub bump_course_id: Option<i64>,
    pub bump_price_cents: Option<i32>,
    pub bump_headline: Option<String>,
    pub upsell_course_id: Option<i64>,
    pub upsell_price_cents: Option<i32>,
    pub upsell_headline: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl CourseFunnel {
    pub async fn for_course(course_id: i64) -> laravel::Result<Option<Self>> {
        Self::query().filter(Self::course_id.eq(course_id)).first().await
    }
}
