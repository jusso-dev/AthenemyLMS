use std::collections::HashMap;

use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use serde::Serialize;
use serde_json::json;

use crate::actions::events::{self, NewEvent};
use crate::actions::{authoring, enrollments, invitations};
use crate::models::{
    BulkImport, Cohort, CohortMembership, Course, CoursePolicy, CourseStatus, CourseVisibility, Enrollment,
    Organization, OrganizationPolicy, OrganizationRole, User,
};

/// Imports with more rows than this run on the queue; smaller ones commit inline.
pub const INLINE_ROWS: usize = 200;
pub const MAX_ROWS: usize = 20_000;
const CHUNK: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Users,
    Courses,
    Enrollments,
}

impl Kind {
    pub fn parse(kind: &str) -> Option<Self> {
        match kind {
            "users" => Some(Self::Users),
            "courses" => Some(Self::Courses),
            "enrollments" => Some(Self::Enrollments),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Users => "users",
            Self::Courses => "courses",
            Self::Enrollments => "enrollments",
        }
    }

    pub fn columns(self) -> &'static [&'static str] {
        match self {
            Self::Users => &[
                "email",
                "name",
                "password",
                "role",
                "course",
                "course_role",
                "organization",
                "org_role",
                "cohort",
                "locale",
            ],
            Self::Courses => &[
                "short_name",
                "title",
                "description",
                "status",
                "visibility",
                "price_cents",
                "organization",
            ],
            Self::Enrollments => &["email", "course", "role", "action"],
        }
    }

    pub fn required(self) -> &'static [&'static str] {
        match self {
            Self::Users => &["email"],
            Self::Courses => &["short_name"],
            Self::Enrollments => &["email", "course"],
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct RowError {
    pub row: usize,
    pub message: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct RowPlan {
    pub row: usize,
    pub action: String,
    pub summary: String,
}

#[derive(Default, Serialize)]
pub struct Preview {
    pub rows: Vec<RowPlan>,
    pub errors: Vec<RowError>,
    pub total: usize,
    pub creates: usize,
    pub updates: usize,
}

type Row = HashMap<String, String>;

pub fn parse(bytes: &[u8], kind: Kind) -> Result<Vec<Row>, String> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .flexible(true)
        .from_reader(bytes);
    let headers: Vec<String> = reader
        .headers()
        .map_err(|_| "The file isn't valid CSV.".to_owned())?
        .iter()
        .map(|header| header.trim().trim_start_matches('\u{feff}').to_ascii_lowercase())
        .collect();
    for required in kind.required() {
        if !headers.iter().any(|header| header == required) {
            return Err(format!("The CSV needs a `{required}` column."));
        }
    }
    let unknown: Vec<&String> = headers
        .iter()
        .filter(|header| !kind.columns().contains(&header.as_str()))
        .collect();
    if !unknown.is_empty() {
        return Err(format!(
            "Unknown column(s): {}. Allowed: {}.",
            unknown
                .iter()
                .map(|column| column.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            kind.columns().join(", ")
        ));
    }

    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|error| format!("Row {}: {error}", rows.len() + 2))?;
        let row: Row = headers
            .iter()
            .zip(record.iter())
            .map(|(header, value)| (header.clone(), value.trim().to_owned()))
            .filter(|(_, value)| !value.is_empty())
            .collect();
        if !row.is_empty() {
            rows.push(row);
        }
        if rows.len() > MAX_ROWS {
            return Err(format!("Files can have at most {MAX_ROWS} rows."));
        }
    }

    Ok(rows)
}

/// Who is importing and where: a site admin may import anywhere; an organisation admin with
/// `users.import` only into their organisation and its courses.
pub struct Scope {
    pub actor: User,
    pub organization: Option<Organization>,
}

impl Scope {
    pub async fn authorize(actor: User, organization_id: Option<i64>) -> laravel::Result<Self> {
        let organization = match organization_id {
            Some(id) => {
                let organization = Organization::find(id).await?.ok_or_else(|| laravel::abort(404))?;
                OrganizationPolicy::require(&actor, &organization, "users.import").await?;
                Some(organization)
            }
            None => {
                laravel::abort_unless(actor.is_admin(), 403)?;
                None
            }
        };

        Ok(Self { actor, organization })
    }

    async fn course(&self, reference: &str) -> laravel::Result<Option<Course>> {
        let course = Course::query()
            .filter(Course::short_name.eq(reference) | Course::slug.eq(reference))
            .first()
            .await?;
        let Some(course) = course else {
            return Ok(None);
        };
        if let Some(organization) = &self.organization
            && course.organization_id != Some(organization.id)
        {
            return Ok(None);
        }
        if !self.actor.can(CoursePolicy::manage, &course).await?
            && !self.actor.is_admin()
            && self.organization.is_none()
        {
            return Ok(None);
        }

        Ok(Some(course))
    }

    async fn organization(&self, reference: Option<&str>) -> laravel::Result<Result<Option<Organization>, String>> {
        match (reference, &self.organization) {
            (None, scoped) => Ok(Ok(scoped.clone())),
            (Some(slug), Some(scoped)) if scoped.slug == slug => Ok(Ok(Some(scoped.clone()))),
            (Some(slug), Some(_)) => Ok(Err(format!(
                "You can only import into your own organisation, not `{slug}`."
            ))),
            (Some(slug), None) => Ok(Organization::query()
                .filter(Organization::slug.eq(slug))
                .first()
                .await?
                .map(Some)
                .ok_or_else(|| format!("No organisation has the slug `{slug}`."))),
        }
    }
}

/// Validates every row and describes what committing would do, without writing anything.
pub async fn preview(scope: &Scope, kind: Kind, rows: &[Row]) -> laravel::Result<Preview> {
    let mut preview = Preview {
        total: rows.len(),
        ..Default::default()
    };
    let mut seen: HashMap<String, usize> = HashMap::new();

    for (index, row) in rows.iter().enumerate() {
        let line = index + 2;
        let key = row_key(kind, row);
        if let Some(first) = seen.insert(key, line) {
            preview.errors.push(RowError {
                row: line,
                message: format!("Duplicate of row {first}."),
            });
            continue;
        }

        match plan_row(scope, kind, row).await? {
            Ok(plan) => {
                if plan.action == "create" {
                    preview.creates += 1;
                } else {
                    preview.updates += 1;
                }
                preview.rows.push(RowPlan { row: line, ..plan });
            }
            Err(message) => preview.errors.push(RowError { row: line, message }),
        }
    }

    Ok(preview)
}

/// Rows that name the same user (or course, or enrolment) twice are duplicates; only the first
/// one is applied, in both the preview and the commit.
fn row_key(kind: Kind, row: &Row) -> String {
    let get = |name: &str| row.get(name).cloned().unwrap_or_default().to_lowercase();
    match kind {
        Kind::Users => get("email"),
        Kind::Courses => get("short_name"),
        Kind::Enrollments => format!("{}|{}", get("email"), get("course")),
    }
}

async fn plan_row(scope: &Scope, kind: Kind, row: &Row) -> laravel::Result<Result<RowPlan, String>> {
    let get = |name: &str| row.get(name).map(String::as_str);

    Ok(match kind {
        Kind::Users => {
            let email = get("email").unwrap_or_default().to_lowercase();
            if !is_email(&email) {
                return Ok(Err(format!("`{email}` isn't a valid email address.")));
            }
            if let Some(role) = get("role")
                && !["student", "instructor"].contains(&role)
            {
                return Ok(Err(format!("Role must be student or instructor, not `{role}`.")));
            }
            if let Some(locale) = get("locale")
                && !crate::support::i18n::is_supported(locale)
            {
                return Ok(Err(format!("Unsupported locale `{locale}`.")));
            }
            if get("password").is_some_and(|password| password.chars().count() < 8) {
                return Ok(Err("Passwords must be at least 8 characters.".into()));
            }
            let organization = match scope.organization(get("organization")).await? {
                Ok(organization) => organization,
                Err(message) => return Ok(Err(message)),
            };
            if let Some(role) = get("org_role")
                && parse_org_role(role).is_none()
            {
                return Ok(Err(format!(
                    "Organisation role must be admin, instructor or member, not `{role}`."
                )));
            }
            if get("cohort").is_some() && get("course").is_none() {
                return Ok(Err("A cohort needs a course column on the same row.".into()));
            }
            let mut notes = Vec::new();
            if let Some(reference) = get("course") {
                let Some(course) = scope.course(reference).await? else {
                    return Ok(Err(format!("No course you manage has the short name `{reference}`.")));
                };
                if let Some(role) = get("course_role")
                    && !["student", "teacher"].contains(&role)
                {
                    return Ok(Err(format!("Course role must be student or teacher, not `{role}`.")));
                }
                notes.push(format!("enrol in {}", course.title));
                if let Some(cohort) = get("cohort") {
                    notes.push(format!("cohort {cohort}"));
                }
            }
            if let Some(organization) = organization {
                notes.push(format!("join {}", organization.name));
            }
            let exists = User::query().filter(User::email.eq(&email)).exists().await?;
            if !exists && get("name").is_none() {
                return Ok(Err("New users need a name.".into()));
            }
            if exists && !scope.actor.is_admin() && (get("name").is_some() || get("role").is_some()) {
                notes.push("existing account: name and site role unchanged".into());
            }
            RowPlan {
                row: 0,
                action: if exists { "update" } else { "create" }.into(),
                summary: format!(
                    "{email}{}",
                    if notes.is_empty() {
                        String::new()
                    } else {
                        format!(" — {}", notes.join(", "))
                    }
                ),
            }
            .into()
        }
        Kind::Courses => {
            let short_name = get("short_name").unwrap_or_default();
            if short_name.chars().count() > 100 {
                return Ok(Err("Short names can be at most 100 characters.".into()));
            }
            if let Some(status) = get("status")
                && !["draft", "published", "archived"].contains(&status)
            {
                return Ok(Err(format!(
                    "Status must be draft, published or archived, not `{status}`."
                )));
            }
            if let Some(visibility) = get("visibility")
                && !["public", "organization", "hidden"].contains(&visibility)
            {
                return Ok(Err(format!(
                    "Visibility must be public, organization or hidden, not `{visibility}`."
                )));
            }
            if get("price_cents").is_some_and(|price| price.parse::<u32>().is_err()) {
                return Ok(Err("price_cents must be a whole number of cents.".into()));
            }
            if let Err(message) = scope.organization(get("organization")).await? {
                return Ok(Err(message));
            }
            let existing = Course::query()
                .filter(Course::short_name.eq(short_name))
                .first()
                .await?;
            match existing {
                Some(course) => {
                    if scope.course(short_name).await?.is_none() {
                        return Ok(Err(format!("`{short_name}` belongs to a course you can't manage.")));
                    }
                    RowPlan {
                        row: 0,
                        action: "update".into(),
                        summary: format!("{short_name} — {}", course.title),
                    }
                    .into()
                }
                None => {
                    let Some(title) = get("title").filter(|title| title.chars().count() >= 3) else {
                        return Ok(Err("New courses need a title of at least 3 characters.".into()));
                    };
                    RowPlan {
                        row: 0,
                        action: "create".into(),
                        summary: format!("{short_name} — {title}"),
                    }
                    .into()
                }
            }
        }
        Kind::Enrollments => {
            let email = get("email").unwrap_or_default().to_lowercase();
            let Some(user) = User::query().filter(User::email.eq(&email)).first().await? else {
                return Ok(Err(format!("No user has the email `{email}`.")));
            };
            let reference = get("course").unwrap_or_default();
            let Some(course) = scope.course(reference).await? else {
                return Ok(Err(format!("No course you manage has the short name `{reference}`.")));
            };
            let action = get("action").unwrap_or("enrol");
            if !["enrol", "unenrol"].contains(&action) {
                return Ok(Err(format!("Action must be enrol or unenrol, not `{action}`.")));
            }
            if let Some(role) = get("role")
                && !["student", "teacher"].contains(&role)
            {
                return Ok(Err(format!("Role must be student or teacher, not `{role}`.")));
            }
            let existing = Enrollment::find_for(user.id, course.id).await?;
            RowPlan {
                row: 0,
                action: if existing.is_some() || action == "unenrol" {
                    "update"
                } else {
                    "create"
                }
                .into(),
                summary: format!("{action} {} in {}", user.email, course.title),
            }
            .into()
        }
    })
}

impl From<RowPlan> for Result<RowPlan, String> {
    fn from(plan: RowPlan) -> Self {
        Ok(plan)
    }
}

/// Applies valid rows in chunks, recording progress on the import so the UI can show it.
pub async fn commit(import: &mut BulkImport) -> laravel::Result<()> {
    let kind = Kind::parse(&import.kind).ok_or_else(|| laravel::abort(422))?;
    let actor = User::find_or_fail(import.user_id).await?;
    let scope = Scope {
        organization: match import.organization_id {
            Some(id) => Organization::find(id).await?,
            None => None,
        },
        actor,
    };
    let bytes = storage::disk(&crate::support::storage::private())?
        .get(&import.storage_path)
        .await?;
    let rows = parse(&bytes, kind).map_err(laravel::Error::msg)?;

    update!(import {
        status: "running",
        total_rows: rows.len() as i32,
        processed_rows: 0
    })
    .await?;

    let (mut created, mut updated) = (0, 0);
    let mut errors: Vec<RowError> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for (chunk_index, chunk) in rows.chunks(CHUNK).enumerate() {
        for (offset, row) in chunk.iter().enumerate() {
            let line = chunk_index * CHUNK + offset + 2;
            if let Some(first) = seen.insert(row_key(kind, row), line) {
                errors.push(RowError {
                    row: line,
                    message: format!("Duplicate of row {first}."),
                });
                continue;
            }
            match plan_row(&scope, kind, row).await? {
                Ok(plan) => {
                    apply_row(&scope, kind, row).await?;
                    if plan.action == "create" {
                        created += 1;
                    } else {
                        updated += 1;
                    }
                }
                Err(message) => errors.push(RowError { row: line, message }),
            }
        }
        update!(import {
            processed_rows: ((chunk_index + 1) * CHUNK).min(rows.len()) as i32,
            created_count: created,
            updated_count: updated,
            error_count: errors.len() as i32,
        })
        .await?;
    }

    update!(import {
        status: "completed",
        errors: json!(errors),
        finished_at: Some(laravel::now().timestamp()),
    })
    .await?;
    let _ = storage::disk(&crate::support::storage::private())?
        .delete(&import.storage_path)
        .await;

    events::record(NewEvent {
        kind: "bulk_import.completed",
        organization_id: import.organization_id,
        user_id: Some(import.user_id),
        course_id: None,
        payload: json!({
            "import_id": import.id, "kind": import.kind, "created": created, "updated": updated, "errors": errors.len(),
        }),
        idempotency_key: Some(format!("bulk_import.completed:{}", import.id)),
    })
    .await
}

async fn apply_row(scope: &Scope, kind: Kind, row: &Row) -> laravel::Result<()> {
    let get = |name: &str| row.get(name).map(String::as_str);

    match kind {
        Kind::Users => {
            let email = get("email").unwrap_or_default().to_lowercase();
            let user = match User::query().filter(User::email.eq(&email)).first().await? {
                Some(mut user) => {
                    if scope.actor.is_admin() {
                        if let Some(name) = get("name") {
                            update!(user { name }).await?;
                        }
                        if let Some(role) = get("role").and_then(parse_site_role) {
                            update!(user { role }).await?;
                        }
                    }
                    if let Some(locale) = get("locale") {
                        update!(user { locale: Some(locale) }).await?;
                    }
                    user
                }
                None => {
                    let password = get("password")
                        .map(str::to_owned)
                        .unwrap_or_else(|| laravel::str::password(24));
                    create!(User {
                        name: get("name").unwrap_or(&email),
                        email: &email,
                        password: password.as_str(),
                        role: get("role")
                            .and_then(parse_site_role)
                            .unwrap_or(crate::models::Role::Student),
                        locale: get("locale"),
                        email_verified_at: Some(laravel::now().timestamp()),
                    })
                    .await?
                }
            };

            if let Ok(Some(organization)) = scope.organization(get("organization")).await? {
                let role = get("org_role")
                    .and_then(parse_org_role)
                    .unwrap_or(OrganizationRole::Member);
                invitations::add_member(organization.id, &user, role).await?;
            }
            if let Some(reference) = get("course")
                && let Some(course) = scope.course(reference).await?
            {
                let enrollment = enrollments::enroll(&user, &course, "bulk_import").await?;
                set_course_role(enrollment, get("course_role")).await?;
                if let Some(cohort) = get("cohort") {
                    join_cohort(&course, &user, cohort).await?;
                }
            }
        }
        Kind::Courses => {
            let short_name = get("short_name").unwrap_or_default();
            let organization_id = scope
                .organization(get("organization"))
                .await?
                .ok()
                .flatten()
                .map(|organization| organization.id);
            let status = get("status").and_then(parse_status);
            let visibility = get("visibility").and_then(parse_visibility);
            let price = get("price_cents").and_then(|price| price.parse::<i32>().ok());

            match Course::query()
                .filter(Course::short_name.eq(short_name))
                .first()
                .await?
            {
                Some(mut course) => {
                    if let Some(title) = get("title") {
                        update!(course { title }).await?;
                    }
                    if let Some(description) = get("description") {
                        update!(course {
                            description: Some(description)
                        })
                        .await?;
                    }
                    if let Some(status) = status {
                        update!(course { status }).await?;
                        if status == CourseStatus::Published && course.published_at.is_none() {
                            update!(course {
                                published_at: Some(laravel::now().timestamp())
                            })
                            .await?;
                        }
                    }
                    if let Some(visibility) = visibility {
                        update!(course { visibility }).await?;
                    }
                    if let Some(price) = price {
                        update!(course { price_cents: price }).await?;
                    }
                }
                None => {
                    let title = get("title").unwrap_or(short_name);
                    let slug = authoring::unique_course_slug(&authoring::slugify(title, "course")).await?;
                    let status = status.unwrap_or(CourseStatus::Draft);
                    create!(Course {
                        instructor_id: scope.actor.id,
                        organization_id,
                        title,
                        short_name: Some(short_name),
                        slug,
                        description: get("description"),
                        status,
                        visibility: visibility.unwrap_or(CourseVisibility::Public),
                        price_cents: price.unwrap_or(0),
                        published_at: (status == CourseStatus::Published).then(|| laravel::now().timestamp()),
                    })
                    .await?;
                }
            }
        }
        Kind::Enrollments => {
            let email = get("email").unwrap_or_default().to_lowercase();
            let Some(user) = User::query().filter(User::email.eq(&email)).first().await? else {
                return Ok(());
            };
            let Some(course) = scope.course(get("course").unwrap_or_default()).await? else {
                return Ok(());
            };
            if get("action") == Some("unenrol") {
                if let Some(mut enrollment) = Enrollment::find_for(user.id, course.id).await?
                    && enrollment.status.grants_access()
                {
                    update!(enrollment {
                        status: crate::models::EnrollmentStatus::Cancelled
                    })
                    .await?;
                    enrollments::record_cancelled(&enrollment, &course, Some(scope.actor.id)).await?;
                }
            } else {
                let enrollment = enrollments::enroll(&user, &course, "bulk_import").await?;
                set_course_role(enrollment, get("role")).await?;
            }
        }
    }

    Ok(())
}

async fn set_course_role(mut enrollment: Enrollment, role: Option<&str>) -> laravel::Result<()> {
    if let Some(role) = role
        && enrollment.role != role
    {
        update!(enrollment { role }).await?;
    }
    Ok(())
}

async fn join_cohort(course: &Course, user: &User, name: &str) -> laravel::Result<()> {
    let cohort = match Cohort::query()
        .filter(Cohort::course_id.eq(course.id) & Cohort::name.eq(name))
        .first()
        .await?
    {
        Some(cohort) => cohort,
        None => {
            create!(Cohort {
                course_id: course.id,
                organization_id: course.organization_id,
                name,
            })
            .await?
        }
    };
    let exists = CohortMembership::query()
        .filter(CohortMembership::cohort_id.eq(cohort.id) & CohortMembership::user_id.eq(user.id))
        .exists()
        .await?;
    if !exists {
        create!(CohortMembership {
            cohort_id: cohort.id,
            user_id: user.id
        })
        .await?;
    }
    Ok(())
}

fn is_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !email.contains(char::is_whitespace)
        && email.len() <= 255
}

fn parse_site_role(role: &str) -> Option<crate::models::Role> {
    match role {
        "student" => Some(crate::models::Role::Student),
        "instructor" => Some(crate::models::Role::Instructor),
        _ => None,
    }
}

fn parse_org_role(role: &str) -> Option<OrganizationRole> {
    match role {
        "admin" => Some(OrganizationRole::Admin),
        "instructor" => Some(OrganizationRole::Instructor),
        "member" => Some(OrganizationRole::Member),
        _ => None,
    }
}

fn parse_status(status: &str) -> Option<CourseStatus> {
    match status {
        "draft" => Some(CourseStatus::Draft),
        "published" => Some(CourseStatus::Published),
        "archived" => Some(CourseStatus::Archived),
        _ => None,
    }
}

fn parse_visibility(visibility: &str) -> Option<CourseVisibility> {
    match visibility {
        "public" => Some(CourseVisibility::Public),
        "organization" => Some(CourseVisibility::Organization),
        "hidden" => Some(CourseVisibility::Hidden),
        _ => None,
    }
}

/// Sample CSVs offered as templates on the import page.
pub fn template(kind: Kind) -> &'static str {
    match kind {
        Kind::Users => {
            "email,name,role,course,course_role,organization,org_role,cohort,locale\nada@example.com,Ada Lovelace,student,LDF101,student,,,,en\n"
        }
        Kind::Courses => {
            "short_name,title,description,status,visibility,price_cents\nLDF101,Learning Design Foundations,An introduction,draft,public,0\n"
        }
        Kind::Enrollments => "email,course,role,action\nada@example.com,LDF101,student,enrol\n",
    }
}
