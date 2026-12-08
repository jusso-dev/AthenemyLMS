use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::auth::{password_resets, registrations, sessions, two_factor_challenges};
use crate::http::handlers::{dashboard, home};

pub fn routes(route: &mut Router) {
    route.get("/", home::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", sessions::create);
        route.post("/login", sessions::store);
        route.get("/register", registrations::create);
        route.post("/register", registrations::store);
        route.get("/forgot-password", password_resets::create);
        route.post("/forgot-password", password_resets::store);
        route.get("/reset-password/{token}", password_resets::edit);
        route.post("/reset-password", password_resets::update);
        route.get("/two-factor-challenge", two_factor_challenges::create);
        route.post("/two-factor-challenge", two_factor_challenges::store);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", sessions::destroy);
        route.get("/dashboard", dashboard::show);
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
