use laravel::db;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::audit;
use crate::http::handlers::commerce::manage::coupons::back;
use crate::http::handlers::commerce::manage::{authorize, cents};
use crate::models::{Course, CourseBundle, CourseBundleItem, CourseStatus, User};

#[laravel::input]
#[validate(authenticated)]
pub struct BundleForm {
    #[validate(required)]
    pub organization_id: i64,
    #[validate(required, max_length(160))]
    pub title: String,
    #[validate(max_length(120), alpha_dash)]
    pub slug: Option<String>,
    #[validate(max_length(2000))]
    pub description: Option<String>,
    #[validate(required, min_value(0))]
    pub price: Decimal,
    #[transform(lowercase)]
    #[validate(required, min_length(3), max_length(3))]
    pub currency: String,
    #[validate(required)]
    pub status: CourseStatus,
    #[validate(required, min_items(1))]
    pub course_ids: Vec<i64>,
}

impl BundleForm {
    fn slug(&self) -> String {
        self.slug
            .clone()
            .filter(|slug| !slug.is_empty())
            .unwrap_or_else(|| self.title.slug())
    }
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<BundleForm>,
) -> laravel::Result<Redirect> {
    let organization = authorize(&user, form.organization_id).await?;
    let slug = form.slug();
    ensure_unique_slug(organization.id, &slug, None).await?;
    let courses = organization_courses(organization.id, &form.course_ids).await?;
    let price_cents = cents(&form.price)?;

    let bundle = db::transaction(async |_| {
        let bundle = create!(CourseBundle {
            organization_id: organization.id,
            title: form.title.as_str(),
            slug: slug.as_str(),
            description: form.description.clone(),
            price_cents,
            currency: form.currency.as_str(),
            status: form.status,
        })
        .await?;
        sync_items(bundle.id, &courses).await?;

        Ok(bundle)
    })
    .await?;

    audit::log(
        Some(organization.id),
        Some(user.id),
        "commerce.bundle.created",
        "course_bundle",
        bundle.id,
        json!({ "slug": bundle.slug }),
    )
    .await?;

    Ok(back(organization.id).with("status", format!("Bundle {} created.", bundle.title)))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<i64>,
    Valid(form): Valid<BundleForm>,
) -> laravel::Result<Redirect> {
    let mut bundle = CourseBundle::find(id).await?.or_abort(404)?;
    let organization = authorize(&user, bundle.organization_id).await?;
    let slug = form.slug();
    ensure_unique_slug(organization.id, &slug, Some(bundle.id)).await?;
    let courses = organization_courses(organization.id, &form.course_ids).await?;
    let price_cents = cents(&form.price)?;

    db::transaction(async |_| {
        update!(bundle {
            title: form.title.as_str(),
            slug: slug.as_str(),
            description: form.description.clone(),
            price_cents,
            currency: form.currency.as_str(),
            status: form.status,
        })
        .await?;
        sync_items(bundle.id, &courses).await
    })
    .await?;

    audit::log(
        Some(organization.id),
        Some(user.id),
        "commerce.bundle.updated",
        "course_bundle",
        bundle.id,
        json!({ "slug": bundle.slug }),
    )
    .await?;

    Ok(back(organization.id).with("status", format!("Bundle {} updated.", bundle.title)))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Redirect> {
    let bundle = CourseBundle::find(id).await?.or_abort(404)?;
    let organization = authorize(&user, bundle.organization_id).await?;

    bundle.clone().delete().await?;
    audit::log(
        Some(organization.id),
        Some(user.id),
        "commerce.bundle.deleted",
        "course_bundle",
        bundle.id,
        json!({ "slug": bundle.slug }),
    )
    .await?;

    Ok(back(organization.id).with("status", format!("Bundle {} deleted.", bundle.title)))
}

async fn ensure_unique_slug(organization_id: i64, slug: &str, except: Option<i64>) -> laravel::Result<()> {
    let taken = CourseBundle::query()
        .filter(CourseBundle::organization_id.eq(organization_id) & CourseBundle::slug.eq(slug))
        .filter(CourseBundle::id.ne(except.unwrap_or(0)))
        .exists()
        .await?;
    if taken {
        invalid!(slug => "Another bundle already uses that URL.");
    }

    Ok(())
}

/// Only the organisation's own courses may be bundled, in the order they were picked.
async fn organization_courses(organization_id: i64, ids: &[i64]) -> laravel::Result<Vec<i64>> {
    let owned = Course::query()
        .filter(Course::organization_id.eq(organization_id) & Course::id.is_in(ids))
        .pluck(Course::id)
        .await?;
    let mut picked: Vec<i64> = Vec::new();
    for id in ids {
        if owned.contains(id) && !picked.contains(id) {
            picked.push(*id);
        }
    }
    if picked.len() != ids.iter().collect::<std::collections::HashSet<_>>().len() {
        invalid!(course_ids => "Pick courses from this organisation.");
    }

    Ok(picked)
}

async fn sync_items(bundle_id: i64, course_ids: &[i64]) -> laravel::Result<()> {
    CourseBundleItem::query()
        .filter(CourseBundleItem::course_bundle_id.eq(bundle_id))
        .delete()
        .await?;
    for (position, course_id) in course_ids.iter().enumerate() {
        create!(CourseBundleItem {
            course_bundle_id: bundle_id,
            course_id: *course_id,
            position: position as i32,
        })
        .await?;
    }

    Ok(())
}
