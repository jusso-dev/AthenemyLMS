use laravel::http::{Download, UploadedFile};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::audit;
use crate::actions::bulk_import::{self, INLINE_ROWS, Kind, Scope};
use crate::jobs::platform_admin::RunBulkImport;
use crate::models::{BulkImport, OrganizationMembership, User};
use crate::support::storage::private;

#[laravel::query]
pub struct ImportFilters {
    organization: Option<i64>,
}

/// The import page: upload, preview, and recent imports with their progress.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<ImportFilters>,
) -> laravel::Result<Page> {
    let organizations = importable_organizations(&user).await?;
    laravel::abort_unless(user.is_admin() || !organizations.is_empty(), 403)?;

    let imports = BulkImport::query()
        .filter(BulkImport::user_id.eq(user.id))
        .order_by(BulkImport::id.desc())
        .limit(20)
        .get()
        .await?;

    Ok(inertia::render(
        "bulk/Index",
        props! {
            imports,
            organizations,
            organization => filters.organization,
            site_admin => user.is_admin(),
            kinds => [Kind::Users, Kind::Courses, Kind::Enrollments].iter().map(|kind| json!({
                "key": kind.as_str(),
                "columns": kind.columns(),
                "required": kind.required(),
            })).collect::<Vec<_>>(),
            inline_rows => INLINE_ROWS,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct UploadImport {
    #[validate(required, one_of("users", "courses", "enrollments"))]
    kind: String,
    #[validate(required, extensions("csv", "txt"), max_kilobytes(10240))]
    file: UploadedFile,
    organization_id: Option<i64>,
}

/// Uploads a CSV and returns its dry-run preview; nothing is written until it's committed.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<UploadImport>,
) -> laravel::Result<Page> {
    let kind = Kind::parse(&form.kind).ok_or_else(|| laravel::abort(422))?;
    let scope = Scope::authorize(user.clone(), form.organization_id).await?;
    let bytes = form.file.bytes().await?;
    let rows = match bulk_import::parse(&bytes, kind) {
        Ok(rows) if rows.is_empty() => invalid!(file => "The CSV has no data rows."),
        Ok(rows) => rows,
        Err(message) => invalid!(file => message),
    };
    let preview = bulk_import::preview(&scope, kind, &rows).await?;

    let path = format!("imports/{}-{}.csv", user.id, laravel::str::random(16).to_lowercase());
    storage::disk(&private())?.put(&path, bytes.to_vec()).await?;
    let import = create!(BulkImport {
        organization_id: form.organization_id,
        user_id: user.id,
        kind: kind.as_str(),
        filename: form.file.client_name(),
        storage_path: path,
        status: "previewed",
        total_rows: preview.total as i32,
        error_count: preview.errors.len() as i32,
        errors: json!(preview.errors),
    })
    .await?;

    Ok(inertia::render(
        "bulk/Preview",
        props! { import, preview, kind => kind.as_str() },
    ))
}

/// Commits a previewed import: small files inline, large ones on the queue.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut bulk_import: BulkImport,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(bulk_import.user_id == user.id, 404)?;
    laravel::abort_unless(bulk_import.status == "previewed", 409)?;
    Scope::authorize(user.clone(), bulk_import.organization_id).await?;

    update!(bulk_import { status: "queued" }).await?;
    audit::log(
        bulk_import.organization_id,
        Some(user.id),
        "bulk_import.committed",
        "bulk_import",
        bulk_import.id,
        json!({ "kind": bulk_import.kind, "rows": bulk_import.total_rows }),
    )
    .await?;

    if bulk_import.total_rows as usize <= INLINE_ROWS {
        bulk_import::commit(&mut bulk_import).await?;
        return Ok(
            Redirect::to(format!("/dashboard/admin/imports/{}", bulk_import.id)).with("status", "Import complete.")
        );
    }
    RunBulkImport {
        import_id: bulk_import.id,
    }
    .dispatch()
    .await?;

    Ok(Redirect::to(format!("/dashboard/admin/imports/{}", bulk_import.id))
        .with("status", "Import queued. This page updates as it runs."))
}

pub async fn show(Authenticated(user): Authenticated<User>, bulk_import: BulkImport) -> laravel::Result<Page> {
    laravel::abort_unless(bulk_import.user_id == user.id || user.is_admin(), 404)?;

    Ok(inertia::render("bulk/Show", props! { import => bulk_import }))
}

pub async fn template(Params(kind): Params<String>) -> laravel::Result<Download> {
    let kind = Kind::parse(&kind).ok_or_else(|| laravel::abort(404))?;

    Ok(Download::new(
        format!("{}-template.csv", kind.as_str()),
        bulk_import::template(kind),
    ))
}

async fn importable_organizations(user: &User) -> laravel::Result<Vec<serde_json::Value>> {
    let ids = OrganizationMembership::organization_ids_with(user.id, "users.import").await?;
    Ok(crate::models::Organization::query()
        .filter(crate::models::Organization::id.is_in(ids))
        .order_by(crate::models::Organization::name)
        .get()
        .await?
        .iter()
        .map(|organization| json!({ "id": organization.id, "name": organization.name, "slug": organization.slug }))
        .collect())
}
