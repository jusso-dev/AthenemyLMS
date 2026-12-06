use app::actions::commerce::stripe::{self, SignatureError};
use app::mail::commerce::PurchaseReceipt;
use app::models::{
    CommerceCoupon, Course, CourseBundle, CourseBundleItem, CourseStatus, DiscountType, Enrollment, EnrollmentStatus,
    LearningEvent, Organization, OrganizationMembership, OrganizationRole, Payment, PaymentStatus, User,
};
use laravel::http::client;
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::Value;

const SECRET: &str = "whsec_test_commerce";

fn stripe_app() -> Application {
    app::testing::configure()
        .with_env("STRIPE_SECRET_KEY", "sk_test_commerce")
        .with_env("STRIPE_WEBHOOK_SECRET", SECRET)
        .with_env("PAYMENTS_FAKE", "false")
        .create()
}

fn fake_payments_app() -> Application {
    app::testing::configure()
        .with_env("STRIPE_SECRET_KEY", "")
        .with_env("STRIPE_WEBHOOK_SECRET", "")
        .with_env("PAYMENTS_FAKE", "true")
        .create()
}

fn unconfigured_app() -> Application {
    app::testing::configure()
        .with_env("STRIPE_SECRET_KEY", "")
        .with_env("STRIPE_WEBHOOK_SECRET", "")
        .with_env("PAYMENTS_FAKE", "false")
        .create()
}

fn now() -> i64 {
    laravel::now().timestamp().as_second()
}

async fn organization() -> laravel::Result<Organization> {
    Organization::factory().create().await
}

async fn priced_course(organization: &Organization, cents: i32) -> laravel::Result<Course> {
    create!(Course::factory().published().priced(cents) { organization_id: Some(organization.id) }).await
}

async fn coupon(organization: &Organization, code: &str, percent: i32) -> laravel::Result<CommerceCoupon> {
    create!(CommerceCoupon {
        organization_id: organization.id,
        code,
        discount_type: DiscountType::Percent,
        percent_off: percent,
        currency: "usd",
        active: true,
    })
    .await
}

async fn pending_payment(user: &User, course: &Course, session: &str) -> laravel::Result<Payment> {
    create!(Payment {
        user_id: user.id,
        course_id: Some(course.id),
        stripe_session_id: Some(session.to_owned()),
        amount_cents: course.price_cents,
        currency: "usd",
        status: PaymentStatus::Pending,
    })
    .await
}

async fn paid_payment(user: &User, course: &Course, intent: &str) -> laravel::Result<Payment> {
    let payment = create!(Payment {
        user_id: user.id,
        course_id: Some(course.id),
        stripe_payment_id: Some(intent.to_owned()),
        amount_cents: course.price_cents,
        currency: "usd",
        status: PaymentStatus::Paid,
    })
    .await?;
    app::actions::enrollments::enroll(user, course, "payment").await?;

    Ok(payment)
}

fn event(kind: &str, object: Value, created: i64) -> Value {
    json!({
        "id": format!("evt_{}", laravel::str::random(16)),
        "object": "event",
        "type": kind,
        "created": created,
        "data": { "object": object },
    })
}

fn completed_session(payment: &Payment, intent: &str) -> Value {
    json!({
        "id": payment.stripe_session_id,
        "object": "checkout.session",
        "mode": "payment",
        "payment_status": "paid",
        "payment_intent": intent,
        "amount_total": payment.amount_cents,
        "currency": payment.currency,
        "metadata": { "payment_id": payment.id.to_string(), "user_id": payment.user_id.to_string() },
    })
}

fn charge(intent: &str, amount: i32, refunded: i32) -> Value {
    json!({ "id": "ch_1", "object": "charge", "payment_intent": intent, "amount": amount, "amount_refunded": refunded, "currency": "usd" })
}

fn dispute(intent: &str, status: &str, amount: i32) -> Value {
    json!({ "id": "dp_1", "object": "dispute", "payment_intent": intent, "amount": amount, "status": status, "currency": "usd" })
}

async fn deliver(app: &Application, payload: &Value) -> laravel::testing::TestResponse {
    let body = payload.to_string();
    let signature = stripe::sign(body.as_bytes(), SECRET, now());

    app.post("/webhooks/stripe")
        .header("content-type", "application/json")
        .header("stripe-signature", signature)
        .body(body)
        .await
}

async fn enrollment(user: &User, course: &Course) -> laravel::Result<Enrollment> {
    Ok(Enrollment::find_for(user.id, course.id)
        .await?
        .expect("enrollment exists"))
}

// Signature verification

#[laravel::test]
async fn signatures_verify_against_the_raw_payload(_app: Application) {
    let payload = br#"{"id":"evt_1"}"#;
    let header = stripe::sign(payload, SECRET, 1_700_000_000);

    assert_eq!(
        stripe::verify_signature(payload, &header, SECRET, 1_700_000_100),
        Ok(())
    );
    assert_eq!(
        stripe::verify_signature(b"{\"id\":\"evt_2\"}", &header, SECRET, 1_700_000_100),
        Err(SignatureError::Mismatch)
    );
    assert_eq!(
        stripe::verify_signature(payload, &header, "whsec_other", 1_700_000_100),
        Err(SignatureError::Mismatch)
    );
    assert_eq!(
        stripe::verify_signature(payload, &header, SECRET, 1_700_000_301),
        Err(SignatureError::Expired)
    );
    assert_eq!(
        stripe::verify_signature(payload, "v1=abc", SECRET, 1_700_000_000),
        Err(SignatureError::Malformed)
    );

    let rotated = format!("{header},v1={}", "00".repeat(32));
    assert_eq!(
        stripe::verify_signature(payload, &rotated, SECRET, 1_700_000_000),
        Ok(())
    );
}

#[laravel::test(app = stripe_app)]
async fn webhooks_reject_invalid_and_expired_signatures(app: Application) {
    let body = event("ping", json!({}), now()).to_string();

    app.post("/webhooks/stripe")
        .header("content-type", "application/json")
        .body(body.clone())
        .await
        .assert_status(400);

    app.post("/webhooks/stripe")
        .header("content-type", "application/json")
        .header("stripe-signature", stripe::sign(body.as_bytes(), "whsec_wrong", now()))
        .body(body.clone())
        .await
        .assert_status(400);

    app.post("/webhooks/stripe")
        .header("content-type", "application/json")
        .header("stripe-signature", stripe::sign(body.as_bytes(), SECRET, now() - 301))
        .body(body.clone())
        .await
        .assert_status(400);

    app.post("/webhooks/stripe")
        .header("content-type", "application/json")
        .header("stripe-signature", stripe::sign(body.as_bytes(), SECRET, now()))
        .body(body)
        .await
        .assert_ok()
        .assert_json(json!({ "received": true }));
}

#[laravel::test(app = unconfigured_app)]
async fn webhooks_are_unavailable_without_a_secret(app: Application) {
    app.post("/webhooks/stripe")
        .header("stripe-signature", "t=1,v1=00")
        .body("{}")
        .await
        .assert_status(503);
}

// Checkout

#[laravel::test(app = stripe_app)]
async fn checkout_requires_authentication(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 4900).await?;

    app.get(format!("/courses/{}/checkout", course.slug))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn checkout_shows_the_order_summary(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 5000).await?;
    coupon(&organization, "WELCOME20", 20).await?;
    let learner = User::factory().create().await?;

    app.get(format!("/courses/{}/checkout?coupon=welcome20", course.slug))
        .acting_as(&learner)
        .await
        .assert_inertia()
        .component("commerce/Checkout")
        .equals("quote.price_cents", 5000)
        .equals("quote.discount_cents", 1000)
        .equals("quote.amount_cents", 4000)
        .equals("payments_available", true);

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn checkout_creates_a_stripe_session_and_pending_payment(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 4900).await?;
    let learner = User::factory().create().await?;
    let http = client::fake()
        .with("api.stripe.com/v1/customers", json!({ "id": "cus_123" }))
        .with(
            "api.stripe.com/v1/checkout/sessions",
            json!({ "id": "cs_test_123", "url": "https://checkout.stripe.com/c/pay/cs_test_123" }),
        )
        .prevent_stray_requests();

    app.post(format!("/courses/{}/checkout", course.slug))
        .acting_as(&learner)
        .header("x-inertia", "true")
        .form([("coupon_code", "")])
        .await
        .assert_status(409)
        .assert_header("x-inertia-location", "https://checkout.stripe.com/c/pay/cs_test_123");

    let payment = Payment::query()
        .filter(Payment::user_id.eq(learner.id))
        .first()
        .await?
        .expect("payment recorded");
    assert_eq!(payment.status, PaymentStatus::Pending);
    assert_eq!(payment.amount_cents, 4900);
    assert_eq!(payment.stripe_session_id.as_deref(), Some("cs_test_123"));
    assert_eq!(
        User::find_or_fail(learner.id).await?.stripe_customer_id.as_deref(),
        Some("cus_123")
    );
    assert!(!Enrollment::has_access(learner.id, course.id).await?);

    let (payment_id, user_id, course_id) = (payment.id.to_string(), learner.id.to_string(), course.id.to_string());
    http.assert_sent(|request| {
        let data = request.data();
        request.url().ends_with("/v1/checkout/sessions")
            && request.has_header("authorization", "Bearer sk_test_commerce")
            && data["metadata[payment_id]"] == payment_id.as_str()
            && data["metadata[user_id]"] == user_id.as_str()
            && data["metadata[course_id]"] == course_id.as_str()
            && data["line_items[0][price_data][unit_amount]"] == "4900"
            && data["customer"] == "cus_123"
    });

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn checkout_rejects_unknown_coupons(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 4900).await?;
    let learner = User::factory().create().await?;
    let http = client::fake();

    app.post(format!("/courses/{}/checkout", course.slug))
        .acting_as(&learner)
        .form([("coupon_code", "NOPE")])
        .await
        .assert_invalid(&["coupon_code"]);

    http.assert_nothing_sent();
    app.assert_database_missing("payments", json!({ "user_id": learner.id }))
        .await;

    Ok(())
}

#[laravel::test(app = unconfigured_app)]
async fn checkout_reports_when_payments_are_not_configured(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 4900).await?;
    let learner = User::factory().create().await?;

    app.get(format!("/courses/{}/checkout", course.slug))
        .acting_as(&learner)
        .await
        .assert_inertia()
        .equals("payments_available", false)
        .equals("simulated", false);

    app.post(format!("/courses/{}/checkout", course.slug))
        .acting_as(&learner)
        .form([("coupon_code", "")])
        .await
        .assert_status(503);

    app.assert_database_missing("payments", json!({ "user_id": learner.id }))
        .await;

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn a_full_discount_enrols_without_stripe(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 4900).await?;
    let free = coupon(&organization, "FREE100", 100).await?;
    let learner = User::factory().create().await?;
    let http = client::fake();
    let mail = mail::fake();

    app.post(format!("/courses/{}/checkout", course.slug))
        .acting_as(&learner)
        .form([("coupon_code", "free100")])
        .await
        .assert_redirect();

    http.assert_nothing_sent();
    assert!(Enrollment::has_access(learner.id, course.id).await?);
    assert_eq!(CommerceCoupon::find_or_fail(free.id).await?.redemption_count, 1);
    mail.assert_queued_times::<PurchaseReceipt>(1);

    Ok(())
}

// Coupons

#[laravel::test]
async fn coupon_math_and_limits(_app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let mut percent = coupon(&organization, "TEN", 10).await?;
    assert_eq!(percent.discount_for(4999), 499);
    assert_eq!(percent.discount_for(0), 0);

    let amount = create!(CommerceCoupon {
        organization_id: organization.id,
        code: "FIVER",
        discount_type: DiscountType::Amount,
        amount_off_cents: 500,
        currency: "usd",
    })
    .await?;
    assert_eq!(amount.discount_for(4900), 500);
    assert_eq!(amount.discount_for(300), 300);

    let now = laravel::now().timestamp();
    assert_eq!(percent.unavailable_reason(now), None);

    update!(percent {
        max_redemptions: Some(2),
        redemption_count: 2
    })
    .await?;
    assert_eq!(
        percent.unavailable_reason(now),
        Some("That coupon has reached its redemption limit.")
    );

    update!(percent {
        max_redemptions: None::<i32>,
        ends_at: Some((laravel::now() - 1.days()).timestamp())
    })
    .await?;
    assert_eq!(percent.unavailable_reason(now), Some("That coupon has expired."));

    update!(percent {
        ends_at: None::<laravel::time::Timestamp>,
        starts_at: Some((laravel::now() + 1.days()).timestamp())
    })
    .await?;
    assert_eq!(percent.unavailable_reason(now), Some("That coupon is not active yet."));

    update!(percent {
        starts_at: None::<laravel::time::Timestamp>,
        active: false
    })
    .await?;
    assert_eq!(
        percent.unavailable_reason(now),
        Some("That coupon is no longer active.")
    );

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn exhausted_coupons_are_rejected_at_checkout(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 4900).await?;
    let mut limited = coupon(&organization, "LIMITED", 50).await?;
    update!(limited {
        max_redemptions: Some(1),
        redemption_count: 1
    })
    .await?;
    let learner = User::factory().create().await?;

    app.post(format!("/courses/{}/checkout", course.slug))
        .acting_as(&learner)
        .form([("coupon_code", "LIMITED")])
        .await
        .assert_invalid(&["coupon_code"]);

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn other_organisations_coupons_do_not_apply(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 4900).await?;
    coupon(&organization().await?, "ELSEWHERE", 50).await?;
    let learner = User::factory().create().await?;

    app.post(format!("/courses/{}/checkout", course.slug))
        .acting_as(&learner)
        .form([("coupon_code", "ELSEWHERE")])
        .await
        .assert_invalid(&["coupon_code"]);

    Ok(())
}

// Webhook fulfilment

#[laravel::test(app = stripe_app)]
async fn a_paid_checkout_enrols_the_learner(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 4900).await?;
    let learner = User::factory().create().await?;
    let payment = pending_payment(&learner, &course, "cs_paid").await?;
    let mail = mail::fake();

    deliver(
        &app,
        &event(
            "checkout.session.completed",
            completed_session(&payment, "pi_paid"),
            now(),
        ),
    )
    .await
    .assert_ok();

    let payment = Payment::find_or_fail(payment.id).await?;
    assert_eq!(payment.status, PaymentStatus::Paid);
    assert_eq!(payment.stripe_payment_id.as_deref(), Some("pi_paid"));
    assert!(payment.receipt_sent_at.is_some());
    assert_eq!(enrollment(&learner, &course).await?.method, "payment");
    app.assert_database_has(
        "learning_events",
        json!({ "type": "payment.succeeded", "user_id": learner.id, "course_id": course.id }),
    )
    .await;
    mail.assert_queued_where::<PurchaseReceipt>(|queued| {
        queued.has_to(&learner.email) && queued.mailable().payment_id == payment.id
    });

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn replayed_checkout_events_are_idempotent(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 4900).await?;
    let learner = User::factory().create().await?;
    let mut payment = pending_payment(&learner, &course, "cs_replay").await?;
    let promo = coupon(&organization, "REPLAY", 10).await?;
    update!(payment {
        coupon_id: Some(promo.id)
    })
    .await?;
    let mail = mail::fake();
    let completed = event(
        "checkout.session.completed",
        completed_session(&payment, "pi_replay"),
        now(),
    );

    deliver(&app, &completed).await.assert_ok();
    deliver(&app, &completed).await.assert_ok();
    deliver(
        &app,
        &event(
            "checkout.session.completed",
            completed_session(&payment, "pi_replay"),
            now(),
        ),
    )
    .await
    .assert_ok();

    assert_eq!(CommerceCoupon::find_or_fail(promo.id).await?.redemption_count, 1);
    mail.assert_queued_times::<PurchaseReceipt>(1);
    let succeeded = LearningEvent::query()
        .filter(LearningEvent::kind.eq("payment.succeeded") & LearningEvent::user_id.eq(learner.id))
        .count()
        .await?;
    assert_eq!(succeeded, 1);
    assert_eq!(
        Enrollment::query()
            .filter(Enrollment::user_id.eq(learner.id))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn tampered_checkout_amounts_are_rejected(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 4900).await?;
    let learner = User::factory().create().await?;
    let payment = pending_payment(&learner, &course, "cs_tamper").await?;
    let mut session = completed_session(&payment, "pi_tamper");
    session["amount_total"] = json!(100);

    deliver(&app, &event("checkout.session.completed", session, now()))
        .await
        .assert_status(422);

    assert_eq!(Payment::find_or_fail(payment.id).await?.status, PaymentStatus::Pending);
    assert!(!Enrollment::has_access(learner.id, course.id).await?);

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn expired_sessions_mark_payments_failed(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 4900).await?;
    let learner = User::factory().create().await?;
    let payment = pending_payment(&learner, &course, "cs_expired").await?;

    deliver(
        &app,
        &event("checkout.session.expired", completed_session(&payment, "pi_x"), now()),
    )
    .await
    .assert_ok();

    assert_eq!(Payment::find_or_fail(payment.id).await?.status, PaymentStatus::Failed);
    assert!(!Enrollment::has_access(learner.id, course.id).await?);

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn other_integrations_sessions_are_ignored(app: Application) {
    let session = json!({ "id": "cs_other", "mode": "subscription", "metadata": {} });

    deliver(&app, &event("checkout.session.completed", session, now()))
        .await
        .assert_ok();
}

// Refunds

#[laravel::test(app = stripe_app)]
async fn partial_refunds_keep_access_and_full_refunds_revoke_it(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 5000).await?;
    let learner = User::factory().create().await?;
    let payment = paid_payment(&learner, &course, "pi_refund").await?;

    deliver(&app, &event("charge.refunded", charge("pi_refund", 5000, 2000), now()))
        .await
        .assert_ok();

    let partial = Payment::find_or_fail(payment.id).await?;
    assert_eq!(partial.status, PaymentStatus::PartiallyRefunded);
    assert_eq!(partial.refunded_amount_cents, 2000);
    assert!(Enrollment::has_access(learner.id, course.id).await?);

    deliver(&app, &event("charge.refunded", charge("pi_refund", 5000, 5000), now()))
        .await
        .assert_ok();

    let full = Payment::find_or_fail(payment.id).await?;
    assert_eq!(full.status, PaymentStatus::Refunded);
    assert_eq!(enrollment(&learner, &course).await?.status, EnrollmentStatus::Refunded);
    app.assert_database_has(
        "learning_events",
        json!({ "type": "payment.refunded", "user_id": learner.id }),
    )
    .await;

    deliver(&app, &event("charge.refunded", charge("pi_refund", 5000, 2000), now()))
        .await
        .assert_ok();
    assert_eq!(Payment::find_or_fail(payment.id).await?.refunded_amount_cents, 5000);

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn refunds_arriving_before_checkout_settles_are_retryable(app: Application) {
    deliver(&app, &event("charge.refunded", charge("pi_unknown", 5000, 5000), now()))
        .await
        .assert_status(503);
}

// Disputes

#[laravel::test(app = stripe_app)]
async fn disputes_suspend_access_and_a_won_dispute_restores_it(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 5000).await?;
    let learner = User::factory().create().await?;
    let payment = paid_payment(&learner, &course, "pi_dispute").await?;
    let mut active = enrollment(&learner, &course).await?;
    update!(active {
        status: EnrollmentStatus::Completed,
        completed_at: Some(laravel::now().timestamp())
    })
    .await?;
    let opened = now();

    deliver(
        &app,
        &event(
            "charge.dispute.created",
            dispute("pi_dispute", "needs_response", 5000),
            opened,
        ),
    )
    .await
    .assert_ok();

    let disputed = Payment::find_or_fail(payment.id).await?;
    assert_eq!(disputed.status, PaymentStatus::Disputed);
    assert_eq!(disputed.suspended_enrollment_status.as_deref(), Some("completed"));
    assert_eq!(enrollment(&learner, &course).await?.status, EnrollmentStatus::Suspended);

    deliver(
        &app,
        &event("charge.dispute.closed", dispute("pi_dispute", "won", 5000), opened + 10),
    )
    .await
    .assert_ok();

    let won = Payment::find_or_fail(payment.id).await?;
    assert_eq!(won.status, PaymentStatus::Paid);
    assert_eq!(won.suspended_enrollment_status, None);
    assert_eq!(enrollment(&learner, &course).await?.status, EnrollmentStatus::Completed);

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn stale_dispute_events_are_ignored(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 5000).await?;
    let learner = User::factory().create().await?;
    let payment = paid_payment(&learner, &course, "pi_stale").await?;
    let opened = now();

    deliver(
        &app,
        &event(
            "charge.dispute.created",
            dispute("pi_stale", "needs_response", 5000),
            opened,
        ),
    )
    .await
    .assert_ok();
    deliver(
        &app,
        &event("charge.dispute.closed", dispute("pi_stale", "won", 5000), opened + 20),
    )
    .await
    .assert_ok();
    deliver(
        &app,
        &event(
            "charge.dispute.updated",
            dispute("pi_stale", "under_review", 5000),
            opened + 10,
        ),
    )
    .await
    .assert_ok();

    let payment = Payment::find_or_fail(payment.id).await?;
    assert_eq!(payment.status, PaymentStatus::Paid);
    assert_eq!(payment.dispute_status.as_deref(), Some("won"));
    assert!(Enrollment::has_access(learner.id, course.id).await?);

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn a_lost_dispute_keeps_access_revoked(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 5000).await?;
    let learner = User::factory().create().await?;
    paid_payment(&learner, &course, "pi_lost").await?;
    let opened = now();

    deliver(
        &app,
        &event(
            "charge.dispute.created",
            dispute("pi_lost", "needs_response", 5000),
            opened,
        ),
    )
    .await
    .assert_ok();
    deliver(
        &app,
        &event("charge.dispute.closed", dispute("pi_lost", "lost", 5000), opened + 5),
    )
    .await
    .assert_ok();

    assert!(!Enrollment::has_access(learner.id, course.id).await?);

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn manual_cancellations_are_not_undone_by_a_won_dispute(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 5000).await?;
    let learner = User::factory().create().await?;
    paid_payment(&learner, &course, "pi_manual").await?;
    let opened = now();

    deliver(
        &app,
        &event(
            "charge.dispute.created",
            dispute("pi_manual", "needs_response", 5000),
            opened,
        ),
    )
    .await
    .assert_ok();
    let mut suspended = enrollment(&learner, &course).await?;
    update!(suspended {
        status: EnrollmentStatus::Cancelled
    })
    .await?;
    deliver(
        &app,
        &event("charge.dispute.closed", dispute("pi_manual", "won", 5000), opened + 5),
    )
    .await
    .assert_ok();

    assert_eq!(enrollment(&learner, &course).await?.status, EnrollmentStatus::Cancelled);

    Ok(())
}

// Bundles

#[laravel::test(app = fake_payments_app)]
async fn buying_a_bundle_enrols_every_course(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let first = priced_course(&organization, 3000).await?;
    let second = priced_course(&organization, 4000).await?;
    let bundle = create!(CourseBundle {
        organization_id: organization.id,
        title: "Everything",
        slug: "everything",
        price_cents: 5000,
        currency: "usd",
        status: CourseStatus::Published,
    })
    .await?;
    for (position, course) in [&first, &second].into_iter().enumerate() {
        create!(CourseBundleItem {
            course_bundle_id: bundle.id,
            course_id: course.id,
            position: position as i32
        })
        .await?;
    }
    let learner = User::factory().create().await?;
    let mail = mail::fake();

    app.post(format!("/bundles/{}/everything", organization.slug))
        .acting_as(&learner)
        .form([("coupon_code", "")])
        .await
        .assert_redirect();
    let payment = Payment::query()
        .filter(Payment::user_id.eq(learner.id))
        .first()
        .await?
        .expect("payment recorded");
    assert_eq!(payment.bundle_id, Some(bundle.id));
    assert_eq!(payment.amount_cents, 5000);

    app.post(format!("/checkout/simulate/{}", payment.id))
        .acting_as(&learner)
        .await
        .assert_redirect();

    assert!(Enrollment::has_access(learner.id, first.id).await?);
    assert!(Enrollment::has_access(learner.id, second.id).await?);
    mail.assert_queued_times::<PurchaseReceipt>(1);

    Ok(())
}

#[laravel::test(app = fake_payments_app)]
async fn draft_bundles_cannot_be_bought(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    create!(CourseBundle {
        organization_id: organization.id,
        title: "Secret",
        slug: "secret",
        currency: "usd",
        status: CourseStatus::Draft,
    })
    .await?;
    let learner = User::factory().create().await?;

    app.get(format!("/bundles/{}/secret", organization.slug))
        .acting_as(&learner)
        .await
        .assert_not_found();

    Ok(())
}

// Simulated payments

#[laravel::test(app = fake_payments_app)]
async fn the_simulated_payment_path_buys_a_course_without_stripe(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 4900).await?;
    let learner = User::factory().create().await?;
    let http = client::fake();

    app.post(format!("/courses/{}/checkout", course.slug))
        .acting_as(&learner)
        .form([("coupon_code", "")])
        .await
        .assert_redirect_contains("/checkout/simulate/");
    let payment = Payment::query()
        .filter(Payment::user_id.eq(learner.id))
        .first()
        .await?
        .expect("payment recorded");

    app.get(format!("/checkout/simulate/{}", payment.id))
        .acting_as(&learner)
        .await
        .assert_inertia()
        .component("commerce/SimulatedPayment");
    app.post(format!("/checkout/simulate/{}", payment.id))
        .acting_as(&learner)
        .await
        .assert_redirect_to(format!("/checkout/success?payment={}", payment.id));

    http.assert_nothing_sent();
    assert_eq!(Payment::find_or_fail(payment.id).await?.status, PaymentStatus::Paid);
    assert!(Enrollment::has_access(learner.id, course.id).await?);

    app.get(format!("/checkout/success?payment={}", payment.id))
        .acting_as(&learner)
        .await
        .assert_inertia()
        .component("commerce/Success")
        .equals("payment.status", "paid");

    Ok(())
}

#[laravel::test(app = fake_payments_app)]
async fn simulated_payments_belong_to_their_buyer(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 4900).await?;
    let buyer = User::factory().create().await?;
    let payment = pending_payment(&buyer, &course, "cs_sim").await?;
    let intruder = User::factory().create().await?;

    app.post(format!("/checkout/simulate/{}", payment.id))
        .acting_as(&intruder)
        .await
        .assert_not_found();

    assert_eq!(Payment::find_or_fail(payment.id).await?.status, PaymentStatus::Pending);

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn simulated_payments_are_off_unless_the_flag_is_set(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 4900).await?;
    let learner = User::factory().create().await?;
    let payment = pending_payment(&learner, &course, "cs_noflag").await?;

    app.get(format!("/checkout/simulate/{}", payment.id))
        .acting_as(&learner)
        .await
        .assert_not_found();
    app.post(format!("/checkout/simulate/{}", payment.id))
        .acting_as(&learner)
        .await
        .assert_not_found();

    assert_eq!(Payment::find_or_fail(payment.id).await?.status, PaymentStatus::Pending);

    Ok(())
}

#[test]
fn simulated_payments_never_run_outside_local_and_testing() {
    use app::actions::commerce::checkout::simulation_allowed;
    use laravel::config::app::Environment;

    assert!(simulation_allowed(true, &Environment::Local));
    assert!(simulation_allowed(true, &Environment::Testing));
    assert!(!simulation_allowed(false, &Environment::Local));
    assert!(!simulation_allowed(true, &Environment::Production));
    assert!(!simulation_allowed(true, &Environment::Staging));
}

#[laravel::test(app = fake_payments_app)]
async fn simulated_purchases_can_be_refunded_without_stripe(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let admin = org_admin(&organization).await?;
    let course = priced_course(&organization, 5000).await?;
    let learner = User::factory().create().await?;
    paid_payment(&learner, &course, "pi_simulated_1").await?;
    let payment = Payment::query()
        .filter(Payment::user_id.eq(learner.id))
        .first()
        .await?
        .expect("payment");
    let http = client::fake();

    app.post(format!("/dashboard/commerce/payments/{}/refunds", payment.id))
        .acting_as(&admin)
        .form([("amount", "")])
        .await
        .assert_redirect();

    http.assert_nothing_sent();
    assert_eq!(Payment::find_or_fail(payment.id).await?.status, PaymentStatus::Refunded);

    Ok(())
}

// Billing portal

#[laravel::test(app = stripe_app)]
async fn the_billing_portal_creates_a_customer_on_first_use(app: Application) -> laravel::Result<()> {
    let learner = User::factory().create().await?;
    let http = client::fake()
        .with("api.stripe.com/v1/customers", json!({ "id": "cus_portal" }))
        .with(
            "api.stripe.com/v1/billing_portal/sessions",
            json!({ "id": "bps_1", "url": "https://billing.stripe.com/p/session/bps_1" }),
        )
        .prevent_stray_requests();

    app.post("/billing/portal")
        .acting_as(&learner)
        .await
        .assert_redirect_to("https://billing.stripe.com/p/session/bps_1");

    assert_eq!(
        User::find_or_fail(learner.id).await?.stripe_customer_id.as_deref(),
        Some("cus_portal")
    );
    http.assert_sent(|request| {
        request.url().ends_with("/v1/billing_portal/sessions") && request.data()["customer"] == "cus_portal"
    });

    Ok(())
}

// Admin dashboard

async fn org_admin(organization: &Organization) -> laravel::Result<User> {
    let admin = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: admin.id,
        role: OrganizationRole::Admin
    })
    .await?;

    Ok(admin)
}

#[laravel::test(app = stripe_app)]
async fn only_organisation_admins_reach_the_commerce_dashboard(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let member = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: member.id,
        role: OrganizationRole::Member
    })
    .await?;
    let admin = org_admin(&organization).await?;

    app.get("/dashboard/commerce").await.assert_redirect_to("/login");
    app.get("/dashboard/commerce")
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.get("/dashboard/commerce")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("commerce/Index")
        .equals("organization.id", organization.id);

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn revenue_is_reported_net_of_refunds(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 5000).await?;
    let admin = org_admin(&organization).await?;
    let mut refunded = paid_payment(&User::factory().create().await?, &course, "pi_r1").await?;
    update!(refunded {
        refunded_amount_cents: 2000,
        status: PaymentStatus::PartiallyRefunded
    })
    .await?;
    paid_payment(&User::factory().create().await?, &course, "pi_r2").await?;
    pending_payment(&User::factory().create().await?, &course, "cs_pending").await?;
    paid_payment(
        &User::factory().create().await?,
        &priced_course(&Organization::factory().create().await?, 9900).await?,
        "pi_other",
    )
    .await?;

    app.get(format!("/dashboard/commerce?organization={}", organization.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("revenue", 1)
        .equals("revenue.0.currency", "usd")
        .equals("revenue.0.gross_cents", 10000)
        .equals("revenue.0.refunded_cents", 2000)
        .equals("revenue.0.net_cents", 8000)
        .has_count("payments.data", 2);

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn admins_can_manage_coupons(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let admin = org_admin(&organization).await?;

    app.post("/dashboard/commerce/coupons")
        .acting_as(&admin)
        .form([
            ("organization_id", organization.id.to_string().as_str()),
            ("code", "spring25"),
            ("discount_type", "percent"),
            ("percent_off", "25"),
            ("currency", "usd"),
            ("active", "1"),
            ("max_redemptions", "50"),
        ])
        .await
        .assert_redirect();
    let coupon = CommerceCoupon::find_code(organization.id, "SPRING25")
        .await?
        .expect("coupon created");
    assert_eq!(coupon.percent_off, Some(25));
    assert_eq!(coupon.max_redemptions, Some(50));

    app.put(format!("/dashboard/commerce/coupons/{}", coupon.id))
        .acting_as(&admin)
        .form([
            ("organization_id", organization.id.to_string().as_str()),
            ("code", "SPRING25"),
            ("discount_type", "amount"),
            ("amount_off", "7.50"),
            ("currency", "usd"),
        ])
        .await
        .assert_redirect();
    let coupon = CommerceCoupon::find_or_fail(coupon.id).await?;
    assert_eq!(coupon.discount_type, DiscountType::Amount);
    assert_eq!(coupon.amount_off_cents, Some(750));
    assert!(!coupon.active);

    app.post("/dashboard/commerce/coupons")
        .acting_as(&admin)
        .form([
            ("organization_id", organization.id.to_string().as_str()),
            ("code", "SPRING25"),
            ("discount_type", "percent"),
            ("percent_off", "10"),
            ("currency", "usd"),
        ])
        .await
        .assert_invalid(&["code"]);

    app.delete(format!("/dashboard/commerce/coupons/{}", coupon.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.assert_model_missing(&coupon).await;

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn admins_cannot_manage_other_organisations_coupons(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let admin = org_admin(&organization).await?;
    let other = Organization::factory().create().await?;
    let theirs = coupon(&other, "THEIRS", 10).await?;

    app.post("/dashboard/commerce/coupons")
        .acting_as(&admin)
        .form([
            ("organization_id", other.id.to_string().as_str()),
            ("code", "SNEAKY"),
            ("discount_type", "percent"),
            ("percent_off", "90"),
            ("currency", "usd"),
        ])
        .await
        .assert_not_found();
    app.delete(format!("/dashboard/commerce/coupons/{}", theirs.id))
        .acting_as(&admin)
        .await
        .assert_not_found();

    app.assert_model_exists(&theirs).await;

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn admins_can_build_bundles_from_their_courses(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let admin = org_admin(&organization).await?;
    let first = priced_course(&organization, 3000).await?;
    let second = priced_course(&organization, 4000).await?;
    let foreign = priced_course(&Organization::factory().create().await?, 1000).await?;
    let org_id = organization.id.to_string();

    app.post("/dashboard/commerce/bundles")
        .acting_as(&admin)
        .form([
            ("organization_id", org_id.as_str()),
            ("title", "Pro Pack"),
            ("price", "59.00"),
            ("currency", "usd"),
            ("status", "published"),
            ("course_ids[]", first.id.to_string().as_str()),
            ("course_ids[]", foreign.id.to_string().as_str()),
        ])
        .await
        .assert_invalid(&["course_ids"]);

    app.post("/dashboard/commerce/bundles")
        .acting_as(&admin)
        .form([
            ("organization_id", org_id.as_str()),
            ("title", "Pro Pack"),
            ("price", "59.00"),
            ("currency", "usd"),
            ("status", "published"),
            ("course_ids[]", second.id.to_string().as_str()),
            ("course_ids[]", first.id.to_string().as_str()),
        ])
        .await
        .assert_redirect();

    let bundle = CourseBundle::query()
        .filter(CourseBundle::organization_id.eq(organization.id))
        .first()
        .await?
        .expect("bundle created");
    assert_eq!(bundle.slug, "pro-pack");
    assert_eq!(bundle.price_cents, 5900);
    let courses = app::actions::commerce::checkout::bundle_courses(bundle.id).await?;
    assert_eq!(
        courses.iter().map(|course| course.id).collect::<Vec<_>>(),
        vec![second.id, first.id]
    );

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn admins_refund_through_stripe(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let admin = org_admin(&organization).await?;
    let course = priced_course(&organization, 5000).await?;
    let learner = User::factory().create().await?;
    let payment = paid_payment(&learner, &course, "pi_admin_refund").await?;
    let http = client::fake()
        .with(
            "api.stripe.com/v1/refunds",
            json!({ "id": "re_1", "status": "succeeded" }),
        )
        .prevent_stray_requests();

    app.post(format!("/dashboard/commerce/payments/{}/refunds", payment.id))
        .acting_as(&admin)
        .form([("amount", "60.00")])
        .await
        .assert_invalid(&["amount"]);

    app.post(format!("/dashboard/commerce/payments/{}/refunds", payment.id))
        .acting_as(&admin)
        .form([("amount", "15.00")])
        .await
        .assert_redirect();

    http.assert_sent(|request| {
        request.url().ends_with("/v1/refunds")
            && request.data()["payment_intent"] == "pi_admin_refund"
            && request.data()["amount"] == "1500"
    });
    let partial = Payment::find_or_fail(payment.id).await?;
    assert_eq!(partial.status, PaymentStatus::PartiallyRefunded);
    assert_eq!(partial.refunded_amount_cents, 1500);

    deliver(
        &app,
        &event("charge.refunded", charge("pi_admin_refund", 5000, 1500), now()),
    )
    .await
    .assert_ok();
    let refund_events = LearningEvent::query()
        .filter(LearningEvent::kind.eq("payment.refunded") & LearningEvent::user_id.eq(learner.id))
        .count()
        .await?;
    assert_eq!(refund_events, 1);

    app.post(format!("/dashboard/commerce/payments/{}/refunds", payment.id))
        .acting_as(&admin)
        .form([("amount", "")])
        .await
        .assert_redirect();
    assert_eq!(Payment::find_or_fail(payment.id).await?.status, PaymentStatus::Refunded);
    assert!(!Enrollment::has_access(learner.id, course.id).await?);

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn other_organisations_cannot_refund_a_payment(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 5000).await?;
    let payment = paid_payment(&User::factory().create().await?, &course, "pi_foreign").await?;
    let outsider = org_admin(&Organization::factory().create().await?).await?;
    let http = client::fake();

    app.post(format!("/dashboard/commerce/payments/{}/refunds", payment.id))
        .acting_as(&outsider)
        .form([("amount", "")])
        .await
        .assert_not_found();

    http.assert_nothing_sent();
    assert_eq!(Payment::find_or_fail(payment.id).await?.status, PaymentStatus::Paid);

    Ok(())
}

// Seeder

#[laravel::test]
async fn the_seeder_creates_the_welcome_coupon_and_a_bundle(_app: Application) -> laravel::Result<()> {
    app::seeders::commerce::commerce().await?;
    assert_eq!(CommerceCoupon::query().count().await?, 0);

    let academy = create!(Organization {
        name: "Academy",
        slug: "academy"
    })
    .await?;
    priced_course(&academy, 4000).await?;
    app::seeders::commerce::commerce().await?;
    app::seeders::commerce::commerce().await?;

    let coupon = CommerceCoupon::find_code(academy.id, "WELCOME20")
        .await?
        .expect("coupon seeded");
    assert_eq!(coupon.percent_off, Some(20));
    assert_eq!(
        CourseBundle::query()
            .filter(CourseBundle::organization_id.eq(academy.id))
            .count()
            .await?,
        1
    );

    Ok(())
}
