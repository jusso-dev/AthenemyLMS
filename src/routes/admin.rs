use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::admin::{
    accounts, billing, dashboard, organizations, passwords, profile, user_suspensions, users,
};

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

        route.get("/dashboard/billing", billing::show);
    });
}
