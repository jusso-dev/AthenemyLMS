use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Course, CourseStatus, Organization, OrganizationMembership, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PaymentStatus {
    Pending,
    Paid,
    Failed,
    Refunded,
    PartiallyRefunded,
    Disputed,
}

#[model]
pub struct Payment {
    pub id: i64,
    pub user_id: i64,
    pub course_id: Option<i64>,
    pub bundle_id: Option<i64>,
    pub coupon_id: Option<i64>,
    pub stripe_session_id: Option<String>,
    pub stripe_payment_id: Option<String>,
    pub amount_cents: i32,
    #[default]
    pub discount_cents: i32,
    #[default]
    pub refunded_amount_cents: i32,
    #[default]
    pub currency: String,
    #[default]
    pub status: PaymentStatus,
    pub stripe_dispute_id: Option<String>,
    pub dispute_status: Option<String>,
    #[default]
    pub dispute_event_created: i64,
    pub suspended_enrollment_status: Option<String>,
    #[serde(skip)]
    pub raw_event: Option<serde_json::Value>,
    pub receipt_sent_at: Option<Timestamp>,
    pub enrollment_email_sent_at: Option<Timestamp>,
    pub subscription_id: Option<i64>,
    pub stripe_invoice_id: Option<String>,
    pub bump_course_id: Option<i64>,
    #[default]
    pub bump_amount_cents: i32,
    pub upsell_of_payment_id: Option<i64>,
    pub affiliate_id: Option<i64>,
    #[default]
    pub affiliate_commission_cents: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub course: BelongsTo<Option<Course>>,
}

#[model]
pub struct CourseBundle {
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
    pub status: CourseStatus,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub items: HasMany<CourseBundleItem>,
}

#[model]
pub struct CourseBundleItem {
    pub id: i64,
    pub course_bundle_id: i64,
    pub course_id: i64,
    #[default]
    pub position: i32,

    #[belongs_to]
    pub course: BelongsTo<Course>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DiscountType {
    Percent,
    Amount,
}

#[model]
pub struct CommerceCoupon {
    pub id: i64,
    pub organization_id: i64,
    pub code: String,
    pub discount_type: DiscountType,
    pub percent_off: Option<i32>,
    pub amount_off_cents: Option<i32>,
    #[default]
    pub currency: String,
    #[default]
    pub active: bool,
    pub starts_at: Option<Timestamp>,
    pub ends_at: Option<Timestamp>,
    pub max_redemptions: Option<i32>,
    #[default]
    pub redemption_count: i32,
    #[default]
    pub reserved_count: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl CommerceCoupon {
    pub fn discount_for(&self, price_cents: i32) -> i32 {
        let discount = match self.discount_type {
            DiscountType::Percent => price_cents * self.percent_off.unwrap_or(0).clamp(0, 100) / 100,
            DiscountType::Amount => self.amount_off_cents.unwrap_or(0).max(0),
        };

        discount.min(price_cents)
    }

    pub fn is_redeemable(&self, now: Timestamp) -> bool {
        self.active
            && self.starts_at.is_none_or(|starts| starts <= now)
            && self.ends_at.is_none_or(|ends| ends > now)
            && self
                .max_redemptions
                .is_none_or(|max| self.redemption_count + self.reserved_count < max)
    }
}

impl CommerceCoupon {
    pub async fn find_code(organization_id: i64, code: &str) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::organization_id.eq(organization_id) & Self::code.eq(code.trim().to_uppercase()))
            .first()
            .await
    }

    pub fn unavailable_reason(&self, now: Timestamp) -> Option<&'static str> {
        if !self.active {
            Some("That coupon is no longer active.")
        } else if self.starts_at.is_some_and(|starts| starts > now) {
            Some("That coupon is not active yet.")
        } else if self.ends_at.is_some_and(|ends| ends <= now) {
            Some("That coupon has expired.")
        } else if self
            .max_redemptions
            .is_some_and(|max| self.redemption_count + self.reserved_count >= max)
        {
            Some("That coupon has reached its redemption limit.")
        } else {
            None
        }
    }
}

impl CourseBundle {
    pub fn is_published(&self) -> bool {
        self.status == CourseStatus::Published
    }
}

/// Site admins and members holding `billing.manage` (owners and admins by default) manage commerce.
pub struct CommercePolicy;

#[policy]
impl CommercePolicy {
    pub async fn manage(user: &User, organization: &Organization) -> laravel::Result<bool> {
        if user.is_admin() {
            return Ok(true);
        }

        OrganizationMembership::has_capability(organization.id, user.id, "billing.manage").await
    }
}

#[factory(Payment)]
pub struct PaymentFactory;

impl PaymentFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Payment> {
        create!(Payment {
            user: User::factory(),
            amount_cents: 4900,
            currency: "usd",
        })
    }

    pub fn paid(self, intent: &str) -> Self {
        let intent = intent.to_owned();
        self.state(move |payment, _| payment.status(PaymentStatus::Paid).stripe_payment_id(intent.clone()))
    }
}
