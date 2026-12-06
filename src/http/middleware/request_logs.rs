use std::time::Instant;

use laravel::auth::Auth;
use laravel::http::{Next, Request, Response, middleware};

use crate::actions::site_reports;
use crate::models::User;

/// Records page requests for the site log viewer and active-user reports. Static assets and
/// health checks are skipped; logging never fails the request.
#[middleware]
pub async fn log_requests(auth: Auth<User>, request: Request, next: Next) -> Response {
    let path = request.path().to_owned();
    if path.starts_with("/build/") || path.starts_with("/storage/") || path == "/up" {
        return next.run(request).await;
    }
    let method = request.method().to_string();
    let ip = request.ip().to_string();
    let user_id = auth.user().await.ok().flatten().map(|user| user.id);
    let started = Instant::now();

    let response = next.run(request).await;

    site_reports::record_request(
        user_id,
        &method,
        &path,
        response.status().as_u16(),
        started.elapsed().as_millis(),
        Some(&ip),
    )
    .await;

    response
}
