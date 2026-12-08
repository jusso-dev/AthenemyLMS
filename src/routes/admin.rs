use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::admin::{
    accounts, dashboard, locales, organizations, passwords, profile, two_factor, user_suspensions, users,
};
use crate::http::handlers::{backups, bulk_imports, site_reports};

/// Routes owned by the `admin` slice. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
    route.middleware(Authenticate).group(|route| {
        route.get("/dashboard/admin", dashboard::show);
        route.get("/dashboard/admin/users", users::index);
        route.put("/dashboard/admin/users/{user}", users::update);
        route.post("/dashboard/admin/users/{user}/suspension", user_suspensions::store);
        route.delete("/dashboard/admin/users/{user}/suspension", user_suspensions::destroy);
        route.get("/dashboard/admin/organizations", organizations::index);

        route.get("/dashboard/settings", profile::show);
        route.post("/dashboard/settings/profile", profile::update);
        route.put("/dashboard/settings/password", passwords::update);
        route.delete("/dashboard/settings/account", accounts::destroy);
        route.post("/dashboard/settings/two-factor", two_factor::store);
        route.put("/dashboard/settings/two-factor", two_factor::update);
        route.delete("/dashboard/settings/two-factor", two_factor::destroy);
        route.put("/dashboard/settings/locale", locales::update);
        route.put(
            "/dashboard/organizations/{organization}/locale",
            locales::organization_update,
        );

        route.get("/dashboard/admin/imports", bulk_imports::index);
        route
            .post("/dashboard/admin/imports", bulk_imports::store)
            .middleware(laravel::http::middleware::LimitUploads::megabytes(11));
        route.get("/dashboard/admin/imports/templates/{kind}", bulk_imports::template);
        route.get("/dashboard/admin/imports/{bulk_import}", bulk_imports::show);
        route.put("/dashboard/admin/imports/{bulk_import}", bulk_imports::update);

        route.get("/dashboard/courses/{course}/backups", backups::index);
        route.post("/dashboard/courses/{course}/backups", backups::store);
        route.get("/dashboard/backups/{course_backup}/download", backups::show);
        route.get("/dashboard/restores", backups::create);
        route
            .post("/dashboard/restores", backups::update)
            .middleware(laravel::http::middleware::LimitUploads::megabytes(501));
        route.get("/dashboard/restores/{course_backup}", backups::restore_show);

        route.get("/dashboard/admin/logs", site_reports::logs);
        route.get("/dashboard/admin/reports/active-users", site_reports::active_users);
        route.get("/dashboard/admin/reports/config-changes", site_reports::config_changes);
        route.get("/dashboard/admin/health", site_reports::health);
        route.post(
            "/dashboard/admin/health/failed-jobs/{id}/retry",
            site_reports::retry_failed_job,
        );
        route.get("/dashboard/courses/{course}/participation", site_reports::participation);
    });
}
