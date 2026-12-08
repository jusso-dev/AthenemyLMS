use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::{audit, lti};
use crate::models::{Course, LtiTool, OrganizationMembership, OrganizationPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct ToolForm {
    #[validate(required, max_length(120))]
    name: String,
    #[validate(required, max_length(255), unique(LtiTool::client_id))]
    client_id: String,
    #[validate(required, url, max_length(512))]
    issuer: String,
    #[validate(required, url, max_length(2048))]
    jwks_url: String,
    #[validate(required, url, max_length(2048))]
    login_url: String,
    #[validate(required, url, max_length(2048))]
    launch_url: String,
    #[validate(url, max_length(2048))]
    deep_link_url: Option<String>,
    #[validate(required, max_length(255))]
    deployment_id: String,
    #[serde(default)]
    #[validate(max_items(3), each(one_of("ags", "nrps", "deep_linking")))]
    services: Vec<String>,
    organization_id: Option<i64>,
}

/// Site admins see every tool; organisation admins with `lti.manage` see their org's tools.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let organizations = manageable_organizations(&user).await?;
    laravel::abort_unless(user.is_admin() || !organizations.is_empty(), 403)?;

    let tools = LtiTool::query()
        .filter((!user.is_admin()).then(|| LtiTool::organization_id.is_in(organizations.clone())))
        .order_by(LtiTool::name)
        .get()
        .await?;
    let key = lti::active_key().await?;

    Ok(inertia::render(
        "lti/Tools",
        props! {
            tools,
            services => lti::SERVICES.iter().map(|(key, label)| json!({ "key": key, "label": label })).collect::<Vec<_>>(),
            platform => json!({
                "issuer": lti::issuer(),
                "jwks_url": format!("{}/.well-known/jwks.json", lti::issuer()),
                "auth_url": format!("{}/lti/authorize", lti::issuer()),
                "token_url": format!("{}/lti/token", lti::issuer()),
                "kid": key.kid,
            }),
            can_rotate => user.is_admin(),
            organizations,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<ToolForm>,
) -> laravel::Result<Redirect> {
    match form.organization_id {
        Some(organization_id) => {
            OrganizationPolicy::capable(&user, organization_id, "lti.manage")
                .await?
                .authorize()?;
        }
        None => laravel::abort_unless(user.is_admin(), 403)?,
    }

    let tool = create!(LtiTool {
        organization_id: form.organization_id,
        name: form.name.trim(),
        client_id: form.client_id.trim(),
        issuer: form.issuer.trim(),
        jwks_url: form.jwks_url.trim(),
        login_url: form.login_url.trim(),
        launch_url: form.launch_url.trim(),
        deep_link_url: form.deep_link_url.as_deref().map(str::trim),
        deployment_id: form.deployment_id.trim(),
        services: json!(form.services),
        created_by_id: user.id,
    })
    .await?;
    audit::log(
        form.organization_id,
        Some(user.id),
        "lti.tool_registered",
        "lti_tool",
        tool.id,
        json!({ "name": tool.name, "client_id": tool.client_id }),
    )
    .await?;

    Ok(Redirect::to("/dashboard/admin/lti-tools").with("status", "External tool registered."))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, lti_tool: LtiTool) -> laravel::Result<Redirect> {
    match lti_tool.organization_id {
        Some(organization_id) => {
            OrganizationPolicy::capable(&user, organization_id, "lti.manage")
                .await?
                .authorize()?;
        }
        None => laravel::abort_unless(user.is_admin(), 404)?,
    }
    audit::log(
        lti_tool.organization_id,
        Some(user.id),
        "lti.tool_removed",
        "lti_tool",
        lti_tool.id,
        json!({ "name": lti_tool.name }),
    )
    .await?;
    lti_tool.delete().await?;

    Ok(Redirect::to("/dashboard/admin/lti-tools").with("status", "External tool removed."))
}

/// Tools a course can use: site-wide tools, and tools registered by the course's organisation.
pub async fn available_for(course: &Course) -> laravel::Result<Vec<LtiTool>> {
    LtiTool::query()
        .filter(match course.organization_id {
            Some(id) => LtiTool::organization_id.is_null() | LtiTool::organization_id.eq(id),
            None => LtiTool::organization_id.is_null(),
        })
        .order_by(LtiTool::name)
        .get()
        .await
}

pub fn ensure_available(tool: &LtiTool, course: &Course) -> laravel::Result<()> {
    laravel::abort_unless(
        tool.organization_id.is_none() || tool.organization_id == course.organization_id,
        404,
    )
}

async fn manageable_organizations(user: &User) -> laravel::Result<Vec<i64>> {
    OrganizationMembership::organization_ids_with(user.id, "lti.manage").await
}
