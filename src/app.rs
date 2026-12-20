use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::SecurityHeaders;
use laravel::{Application, inertia, model};

use crate::config::proxies::Proxies;
use crate::http::middleware::{HandleInertiaRequests, capture_referral, log_requests};
use crate::models::User;
use crate::routes;
use crate::services::smtp::{SmtpConfig, SmtpTransport};

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_config(|config, env| {
            config.set(SmtpConfig::from_env(env));
            config.mail.add_mailer("smtp", MailerConfig::custom("smtp"));
        })
        .with_services(|app| {
            app.mail().extend("smtp", async |app, _mailer| {
                SmtpTransport::new(app.config().section::<SmtpConfig>())
            });
        })
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::catalog::routes)
                .web(routes::learning::routes)
                .web(routes::authoring::routes)
                .web(routes::course_structure::routes)
                .web(routes::assessments::routes)
                .web(routes::organizations::routes)
                .web(routes::portal::routes)
                .web(routes::commerce::routes)
                .web(routes::developer::routes)
                .web(routes::automations::routes)
                .web(routes::analytics::routes)
                .web(routes::scorm::routes)
                .routes(routes::scorm::content_routes)
                .web(routes::social::routes)
                .web(routes::admin::routes)
                .web(routes::achievements::routes)
                .web(routes::messaging::routes)
                .web(routes::lti::routes)
                .routes(routes::lti::service_routes)
                .web(routes::collaboration::routes)
                .routes(routes::collaboration::content_routes)
                .web(routes::web::routes)
                .api(routes::api::routes)
                .routes(routes::webhooks::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, config| {
            if let Some(proxies) = config.section::<Proxies>().entries(config.app.laravel_cloud)
                && let Err(error) = middleware.try_trust_proxies(proxies)
            {
                tracing::warn!("trusting no proxies: {error}");
                middleware.trust_proxies(std::iter::empty::<&str>());
            }

            // Moved off the global stack so the embeddable course widget can opt out of framing guards...
            middleware
                .remove::<SecurityHeaders>()
                .web(|web| {
                    web.prepend(SecurityHeaders);
                    web.append(inertia::middleware(HandleInertiaRequests));
                    web.append(capture_referral);
                    web.append(log_requests);
                })
                .api(|api| {
                    api.prepend(SecurityHeaders);
                });
        })
}

pub fn create() -> Application {
    configure().create()
}
