use app::models::User;
use laravel::testing::prelude::*;

fn default_proxy_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_URL", "https://homelab.tail073805.ts.net:8463"),
            ("TRUSTED_PROXIES", ""),
            ("LARAVEL_CLOUD", "false"),
        ])
        .create()
}

fn homelab_proxy_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_URL", "https://homelab.tail073805.ts.net:8463"),
            ("TRUSTED_PROXIES", "127.0.0.0/8,::1,172.16.0.0/12"),
            ("LARAVEL_CLOUD", "false"),
        ])
        .create()
}

fn production_hosts_app() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("APP_DEBUG", "false"),
            ("APP_URL", "https://homelab.tail073805.ts.net:8463"),
            ("TRUSTED_PROXIES", "127.0.0.0/8,::1,172.16.0.0/12"),
            ("LARAVEL_CLOUD", "false"),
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
            ("LARAVEL_CLOUD", "true"),
        ])
        .create()
}

fn invalid_trusted_proxies_on_cloud_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_URL", "https://homelab.tail073805.ts.net:8463"),
            ("TRUSTED_PROXIES", "172.20.0.1,not-a-cidr"),
            ("LARAVEL_CLOUD", "true"),
        ])
        .create()
}

fn wildcard_trusted_proxies_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_URL", "https://homelab.tail073805.ts.net:8463"),
            ("TRUSTED_PROXIES", "*"),
            ("LARAVEL_CLOUD", "false"),
        ])
        .create()
}

#[laravel::test(app = homelab_proxy_app)]
async fn redirects_preserve_https_behind_configured_docker_reverse_proxy(app: Application) -> laravel::Result<()> {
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

#[laravel::test(app = default_proxy_app)]
async fn default_policy_trusts_only_loopback_and_strips_lan_and_public_forwarded_headers(app: Application) {
    app.get("http://homelab.tail073805.ts.net:8463/dashboard")
        .with_ip([127, 0, 0, 1])
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-host", "homelab.tail073805.ts.net:8463")
        .await
        .assert_redirect()
        .assert_header("location", "https://homelab.tail073805.ts.net:8463/login");

    for peer in [[192, 168, 1, 50], [203, 0, 113, 7]] {
        app.get("http://homelab.tail073805.ts.net:8463/dashboard")
            .with_ip(peer)
            .header("x-forwarded-proto", "https")
            .header("x-forwarded-host", "evil.example.com")
            .await
            .assert_redirect()
            .assert_header("location", "http://homelab.tail073805.ts.net:8463/login");
    }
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
async fn trusted_proxies_none_ignores_forwarded_headers_even_on_cloud(app: Application) {
    app.get("http://homelab.tail073805.ts.net:8463/dashboard")
        .with_ip([127, 0, 0, 1])
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-host", "homelab.tail073805.ts.net:8463")
        .await
        .assert_redirect()
        .assert_header("location", "http://homelab.tail073805.ts.net:8463/login");
}

#[laravel::test(app = invalid_trusted_proxies_on_cloud_app)]
async fn invalid_trusted_proxies_fail_closed_even_on_cloud(app: Application) {
    app.get("http://homelab.tail073805.ts.net:8463/dashboard")
        .with_ip([172, 20, 0, 1])
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-host", "homelab.tail073805.ts.net:8463")
        .await
        .assert_redirect()
        .assert_header("location", "http://homelab.tail073805.ts.net:8463/login");
}

#[laravel::test(app = wildcard_trusted_proxies_app)]
async fn trusted_proxies_wildcard_honors_forwarded_https_from_any_peer(app: Application) {
    app.get("http://homelab.tail073805.ts.net:8463/dashboard")
        .with_ip([203, 0, 113, 7])
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-host", "homelab.tail073805.ts.net:8463")
        .await
        .assert_redirect()
        .assert_header("location", "https://homelab.tail073805.ts.net:8463/login");
}
