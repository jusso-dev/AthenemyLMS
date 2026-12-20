use app::models::User;
use laravel::testing::prelude::*;

fn homelab_app() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "https://homelab.tail073805.ts.net:8463")
        .create()
}

fn production_hosts_app() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("APP_DEBUG", "false"),
            ("APP_URL", "https://homelab.tail073805.ts.net:8463"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .create()
}

fn no_trusted_proxies_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_URL", "https://homelab.tail073805.ts.net:8463"),
            ("TRUSTED_PROXIES", "none"),
        ])
        .create()
}

fn wildcard_trusted_proxies_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_URL", "https://homelab.tail073805.ts.net:8463"),
            ("TRUSTED_PROXIES", "*"),
        ])
        .create()
}

#[laravel::test(app = homelab_app)]
async fn redirects_preserve_https_behind_a_private_reverse_proxy(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    // Plain HTTP request arriving from the Docker bridge gateway behind Tailscale Serve.
    let guest_redirect = app
        .get("http://homelab.tail073805.ts.net:8463/dashboard")
        .with_ip([172, 20, 0, 1])
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-host", "homelab.tail073805.ts.net:8463")
        .header("x-forwarded-for", "100.93.249.34")
        .await;

    guest_redirect
        .assert_redirect()
        .assert_header("location", "https://homelab.tail073805.ts.net:8463/login");

    // Login redirect preserves HTTPS and custom TLS port instead of downgrading to http://.
    let login_redirect = app
        .post("http://homelab.tail073805.ts.net:8463/login")
        .with_ip([172, 20, 0, 1])
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-host", "homelab.tail073805.ts.net:8463")
        .header("x-forwarded-for", "100.93.249.34")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;

    login_redirect
        .assert_redirect()
        .assert_header("location", "https://homelab.tail073805.ts.net:8463/dashboard")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test(app = homelab_app)]
async fn public_peers_cannot_spoof_forwarded_headers_by_default(app: Application) {
    let response = app
        .get("http://homelab.tail073805.ts.net:8463/dashboard")
        .with_ip([203, 0, 113, 7])
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-host", "evil.example.com")
        .await;

    response
        .assert_redirect()
        .assert_header("location", "http://homelab.tail073805.ts.net:8463/login");
}

#[laravel::test(app = production_hosts_app)]
async fn production_rejects_untrusted_hosts_and_accepts_forwarded_app_url_host(app: Application) {
    app.get("http://192.168.1.19:8460/")
        .with_ip([192, 168, 1, 50])
        .await
        .assert_bad_request();

    app.get("http://homelab.tail073805.ts.net:8463/dashboard")
        .with_ip([172, 20, 0, 1])
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-host", "homelab.tail073805.ts.net:8463")
        .await
        .assert_redirect()
        .assert_header("location", "https://homelab.tail073805.ts.net:8463/login");
}

#[laravel::test(app = no_trusted_proxies_app)]
async fn trusted_proxies_none_ignores_forwarded_headers_from_private_peers(app: Application) {
    let response = app
        .get("http://homelab.tail073805.ts.net:8463/dashboard")
        .with_ip([172, 20, 0, 1])
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-host", "homelab.tail073805.ts.net:8463")
        .await;

    response
        .assert_redirect()
        .assert_header("location", "http://homelab.tail073805.ts.net:8463/login");
}

#[laravel::test(app = wildcard_trusted_proxies_app)]
async fn trusted_proxies_wildcard_honors_forwarded_https_from_any_peer(app: Application) {
    let response = app
        .get("http://homelab.tail073805.ts.net:8463/dashboard")
        .with_ip([203, 0, 113, 7])
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-host", "homelab.tail073805.ts.net:8463")
        .await;

    response
        .assert_redirect()
        .assert_header("location", "https://homelab.tail073805.ts.net:8463/login");
}
