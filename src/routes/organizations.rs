use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::organizations::{
    audit_exports, audit_logs, invitation_resends, invitations, members, onboarding, organization_invitations, privacy,
    roles, settings, training_record_exports,
};
use crate::http::middleware::require_two_factor;

/// Routes owned by the `organizations` slice. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
    route.get("/invitations/{token}", invitations::show);

    route.middleware(Authenticate).group(|route| {
        route.post("/invitations/{token}", invitations::store);

        route.get("/onboarding/organization", onboarding::create);
        route.post("/onboarding/organization", onboarding::store);

        route.middleware(require_two_factor).group(|route| {
            route.get("/dashboard/organization", members::index);
            route.put(
                "/dashboard/organization/members/{organization_membership}",
                members::update,
            );
            route.delete(
                "/dashboard/organization/members/{organization_membership}",
                members::destroy,
            );

            route.get("/dashboard/organization/invitations", organization_invitations::index);
            route.post(
                "/dashboard/organizations/{organization}/invitations",
                organization_invitations::store,
            );
            route.delete(
                "/dashboard/organization/invitations/{organization_invitation}",
                organization_invitations::destroy,
            );
            route.post(
                "/dashboard/organization/invitations/{organization_invitation}/resend",
                invitation_resends::store,
            );

            route.get("/dashboard/organization/roles", roles::index);
            route.post("/dashboard/organizations/{organization}/roles", roles::store);
            route.put(
                "/dashboard/organization/roles/{custom_organization_role}",
                roles::update,
            );
            route.delete(
                "/dashboard/organization/roles/{custom_organization_role}",
                roles::destroy,
            );

            route.get("/dashboard/organization/privacy", privacy::show);
            route.put("/dashboard/organizations/{organization}/privacy", privacy::update);

            route.get("/dashboard/organization/audit", audit_logs::index);
            route.get("/dashboard/organization/audit/export", audit_exports::show);
            route.get(
                "/dashboard/organization/training-records/export",
                training_record_exports::show,
            );

            route.get("/dashboard/organization/settings", settings::show);
            route.put("/dashboard/organizations/{organization}", settings::update);
        });
    });
}
