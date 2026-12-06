use laravel::db;
use laravel::model::update;
use serde::Serialize;

use crate::models::{Affiliate, Payment, User};

/// Cookie holding the last `?ref=` affiliate code a visitor arrived with.
pub const COOKIE: &str = "athenemy_ref";
pub const ATTRIBUTION_DAYS: i64 = 30;

pub fn is_code(code: &str) -> bool {
    (3..=40).contains(&code.len())
        && code
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

pub fn normalize(code: &str) -> String {
    code.trim().to_uppercase()
}

/// The active affiliate a buyer was referred by, when it belongs to the seller's organisation.
/// Affiliates never earn commission on their own purchases.
pub async fn referrer(
    code: Option<String>,
    organization_id: Option<i64>,
    buyer: &User,
) -> laravel::Result<Option<Affiliate>> {
    let (Some(code), Some(organization_id)) = (code, organization_id) else {
        return Ok(None);
    };
    if !is_code(&code) {
        return Ok(None);
    }

    let affiliate = Affiliate::query()
        .filter(Affiliate::code.eq(normalize(&code)))
        .filter(Affiliate::organization_id.eq(organization_id) & Affiliate::active.eq(true))
        .first()
        .await?;

    Ok(affiliate.filter(|affiliate| {
        affiliate
            .email
            .as_deref()
            .is_none_or(|email| !email.eq_ignore_ascii_case(&buyer.email))
    }))
}

/// Records the commission on a newly paid, attributed payment.
pub async fn credit(payment: &mut Payment) -> laravel::Result<()> {
    let Some(affiliate_id) = payment.affiliate_id else {
        return Ok(());
    };
    let Some(affiliate) = Affiliate::find(affiliate_id).await? else {
        return Ok(());
    };

    update!(payment {
        affiliate_commission_cents: affiliate.commission_for(payment.amount_cents),
    })
    .await?;

    Ok(())
}

#[derive(Debug, Serialize, db::FromRow)]
pub struct AffiliateReport {
    pub id: i64,
    pub name: String,
    pub email: Option<String>,
    pub code: String,
    pub commission_percent: i32,
    pub active: bool,
    pub conversions: i64,
    pub revenue_cents: i64,
    pub commission_cents: i64,
}

/// Paid conversions per affiliate. Refunded and disputed sales earn no commission.
pub async fn report(organization_id: i64) -> laravel::Result<Vec<AffiliateReport>> {
    db::query!(
        "SELECT a.id, a.name, a.email, a.code, a.commission_percent, a.active,
                COUNT(p.id)::bigint AS conversions,
                COALESCE(SUM(p.amount_cents - p.refunded_amount_cents), 0)::bigint AS revenue_cents,
                COALESCE(SUM(p.affiliate_commission_cents * (p.amount_cents - p.refunded_amount_cents)
                             / NULLIF(p.amount_cents, 0)), 0)::bigint AS commission_cents
         FROM affiliates a
         LEFT JOIN payments p ON p.affiliate_id = a.id AND p.status IN ('paid', 'partially_refunded')
         WHERE a.organization_id = {organization_id}
         GROUP BY a.id
         ORDER BY a.name, a.id"
    )
    .select_as::<AffiliateReport>()
    .await
}
