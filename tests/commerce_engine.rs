use app::actions::commerce::{redemptions, stripe};
use app::mail::enrollments::EnrollmentConfirmation;
use app::models::{
    Affiliate, AutomationRule, BillingInterval, CommerceCoupon, CouponRedemption, Course, CourseFunnel, CourseStatus,
    DiscountType, Enrollment, EnrollmentStatus, Organization, OrganizationMembership, OrganizationRole, Payment,
    PaymentStatus, RedemptionStatus, Subscription, SubscriptionPlan, SubscriptionPlanCourse, SubscriptionStatus, User,
};
use laravel::http::client;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

const SECRET: &str = "whsec_test_engine";

fn stripe_app() -> Application {
    app::testing::configure()
        .with_env("STRIPE_SECRET_KEY", "sk_test_engine")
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

async fn organization() -> laravel::Result<Organization> {
    Organization::factory().create().await
}

async fn priced_course(organization: &Organization, cents: i32) -> laravel::Result<Course> {
    create!(Course::factory().published().priced(cents) { organization_id: Some(organization.id) }).await
}

async fn limited_coupon(organization: &Organization, code: &str, max: i32) -> laravel::Result<CommerceCoupon> {
    create!(CommerceCoupon {
        organization_id: organization.id,
        code,
        discount_type: DiscountType::Percent,
        percent_off: 10,
        currency: "usd",
        active: true,
        max_redemptions: Some(max),
    })
    .await
}

async fn checkout(
    app: &Application,
    buyer: &User,
    course: &Course,
    fields: &[(&str, &str)],
) -> laravel::testing::TestResponse {
    app.post(format!("/courses/{}/checkout", course.slug))
        .acting_as(buyer)
        .form(fields.to_vec())
        .await
}

async fn payment_of(user: &User) -> laravel::Result<Payment> {
    Ok(Payment::query()
        .filter(Payment::user_id.eq(user.id))
        .order_by(Payment::id.desc())
        .first()
        .await?
        .expect("payment"))
}

async fn deliver(app: &Application, kind: &str, object: Value, created: i64) -> laravel::testing::TestResponse {
    let body = json!({
        "id": format!("evt_{}", laravel::str::random(16)),
        "object": "event",
        "type": kind,
        "created": created,
        "data": { "object": object },
    })
    .to_string();
    let signature = stripe::sign(body.as_bytes(), SECRET, laravel::now().timestamp().as_second());

    app.post("/webhooks/stripe")
        .header("content-type", "application/json")
        .header("stripe-signature", signature)
        .body(body)
        .await
}

async fn coupon_counts(coupon: &CommerceCoupon) -> laravel::Result<(i32, i32)> {
    let coupon = CommerceCoupon::find_or_fail(coupon.id).await?;
    Ok((coupon.redemption_count, coupon.reserved_count))
}

// Coupon reservations

#[laravel::test(app = fake_payments_app)]
async fn concurrent_checkouts_never_exceed_a_coupons_limit(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 5000).await?;
    let coupon = limited_coupon(&organization, "ONCE", 1).await?;
    let (first, second) = (User::factory().create().await?, User::factory().create().await?);

    let (a, b) = tokio::join!(
        checkout(&app, &first, &course, &[("coupon_code", "ONCE")]),
        checkout(&app, &second, &course, &[("coupon_code", "ONCE")]),
    );
    let reserved = [a.status(), b.status()]
        .iter()
        .filter(|status| status.is_redirection())
        .count();
    let held = CouponRedemption::query()
        .filter(CouponRedemption::coupon_id.eq(coupon.id))
        .count()
        .await?;
    let discounted = Payment::query()
        .filter(Payment::coupon_id.eq(coupon.id))
        .count()
        .await?;

    assert_eq!(held, 1, "only one checkout may hold the single use");
    assert_eq!(discounted, 1);
    assert!(reserved >= 1);
    assert_eq!(coupon_counts(&coupon).await?, (0, 1));

    Ok(())
}

#[laravel::test(app = fake_payments_app)]
async fn a_held_coupon_blocks_others_until_released(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 5000).await?;
    let coupon = limited_coupon(&organization, "SOLO", 1).await?;
    let (first, second) = (User::factory().create().await?, User::factory().create().await?);

    checkout(&app, &first, &course, &[("coupon_code", "SOLO")])
        .await
        .assert_redirect_contains("/checkout/simulate/");
    checkout(&app, &second, &course, &[("coupon_code", "SOLO")])
        .await
        .assert_invalid(&["coupon_code"]);

    let held = payment_of(&first).await?;
    app.post(format!("/checkout/{}/cancellation", held.id))
        .acting_as(&first)
        .await
        .assert_redirect_to(format!("/courses/{}/checkout", course.slug));
    assert_eq!(Payment::find_or_fail(held.id).await?.status, PaymentStatus::Failed);
    assert_eq!(coupon_counts(&coupon).await?, (0, 0));

    checkout(&app, &second, &course, &[("coupon_code", "SOLO")])
        .await
        .assert_redirect_contains("/checkout/simulate/");
    let payment = payment_of(&second).await?;
    app.post(format!("/checkout/simulate/{}", payment.id))
        .acting_as(&second)
        .await
        .assert_redirect();
    assert_eq!(coupon_counts(&coupon).await?, (1, 0));
    assert_eq!(
        CouponRedemption::first_where(CouponRedemption::payment_id.eq(payment.id))
            .await?
            .expect("redemption")
            .status,
        RedemptionStatus::Confirmed
    );

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn expired_stripe_sessions_release_their_coupon_hold(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 5000).await?;
    let coupon = limited_coupon(&organization, "HOLD", 1).await?;
    let buyer = User::factory().create().await?;
    let _http = client::fake()
        .with("api.stripe.com/v1/customers", json!({ "id": "cus_hold" }))
        .with(
            "api.stripe.com/v1/checkout/sessions",
            json!({ "id": "cs_hold", "url": "https://checkout.stripe.com/c/pay/cs_hold" }),
        );

    app.post(format!("/courses/{}/checkout", course.slug))
        .acting_as(&buyer)
        .header("x-inertia", "true")
        .form([("coupon_code", "HOLD")])
        .await
        .assert_status(409);
    assert_eq!(coupon_counts(&coupon).await?, (0, 1));

    let payment = payment_of(&buyer).await?;
    deliver(
        &app,
        "checkout.session.expired",
        json!({
            "id": "cs_hold", "object": "checkout.session", "mode": "payment",
            "amount_total": payment.amount_cents, "currency": "usd",
            "metadata": { "payment_id": payment.id.to_string(), "user_id": buyer.id.to_string() },
        }),
        laravel::now().timestamp().as_second(),
    )
    .await
    .assert_ok();

    assert_eq!(coupon_counts(&coupon).await?, (0, 0));

    Ok(())
}

#[laravel::test(app = fake_payments_app)]
async fn abandoned_holds_expire_after_a_day(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 5000).await?;
    let coupon = limited_coupon(&organization, "LATER", 1).await?;
    let buyer = User::factory().create().await?;

    checkout(&app, &buyer, &course, &[("coupon_code", "LATER")])
        .await
        .assert_redirect();
    redemptions::release_expired().await?;
    assert_eq!(coupon_counts(&coupon).await?, (0, 1));

    app.travel((redemptions::HOLD_HOURS + 1).hours());
    redemptions::release_expired().await?;
    assert_eq!(coupon_counts(&coupon).await?, (0, 0));
    assert_eq!(payment_of(&buyer).await?.status, PaymentStatus::Failed);

    Ok(())
}

// Enrolment confirmation

#[laravel::test(app = fake_payments_app)]
async fn a_purchase_sends_one_enrollment_confirmation(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 4900).await?;
    let buyer = User::factory().create().await?;
    let mail = mail::fake();

    checkout(&app, &buyer, &course, &[("coupon_code", "")])
        .await
        .assert_redirect();
    let payment = payment_of(&buyer).await?;
    app.post(format!("/checkout/simulate/{}", payment.id))
        .acting_as(&buyer)
        .await
        .assert_redirect();
    app.post(format!("/checkout/simulate/{}", payment.id))
        .acting_as(&buyer)
        .await
        .assert_not_found();

    mail.assert_queued_times::<EnrollmentConfirmation>(1);
    let payment = Payment::find_or_fail(payment.id).await?;
    assert!(payment.enrollment_email_sent_at.is_some());

    Ok(())
}

#[laravel::test]
async fn free_enrolments_send_a_confirmation_once(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = create!(Course::factory().published() {
        organization_id: Some(organization.id),
        self_enrollment: true,
    })
    .await?;
    let learner = User::factory().create().await?;
    let mail = mail::fake();

    app.post(format!("/courses/{}/enrollment", course.slug))
        .acting_as(&learner)
        .form([("enrollment_key", "")])
        .await
        .assert_redirect();
    app::actions::enrollments::enroll(&learner, &course, "self").await?;

    mail.assert_queued_times::<EnrollmentConfirmation>(1);
    assert!(
        Enrollment::find_for(learner.id, course.id)
            .await?
            .expect("enrollment")
            .confirmation_sent_at
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn a_welcome_automation_replaces_the_built_in_email(_app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = create!(Course::factory().published() { organization_id: Some(organization.id) }).await?;
    create!(AutomationRule {
        organization_id: organization.id,
        name: "Welcome",
        event_type: "enrollment.created",
        action_type: "send_email",
        enabled: true,
        config: json!({ "template": "welcome" }),
    })
    .await?;
    let mail = mail::fake();

    app::actions::enrollments::enroll(&User::factory().create().await?, &course, "manual").await?;

    mail.assert_queued_times::<EnrollmentConfirmation>(0);

    Ok(())
}

#[laravel::test]
async fn organisations_can_turn_the_built_in_email_off(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let admin = org_admin(&organization).await?;
    let course = create!(Course::factory().published() { organization_id: Some(organization.id) }).await?;
    let organization_id = organization.id.to_string();
    let mail = mail::fake();

    app.put("/dashboard/commerce/email-settings")
        .acting_as(&admin)
        .form([("organization_id", organization_id.as_str())])
        .await
        .assert_redirect();
    assert!(
        !Organization::find_or_fail(organization.id)
            .await?
            .enrollment_emails_enabled
    );

    app::actions::enrollments::enroll(&User::factory().create().await?, &course, "manual").await?;
    mail.assert_queued_times::<EnrollmentConfirmation>(0);

    Ok(())
}

// Subscriptions

async fn plan(organization: &Organization, courses: &[&Course]) -> laravel::Result<SubscriptionPlan> {
    let plan = create!(SubscriptionPlan {
        organization_id: organization.id,
        title: "All access",
        slug: "all-access",
        price_cents: 1900,
        currency: "usd",
        interval: BillingInterval::Month,
        status: CourseStatus::Published,
    })
    .await?;
    for course in courses {
        create!(SubscriptionPlanCourse {
            subscription_plan_id: plan.id,
            course_id: course.id,
        })
        .await?;
    }

    Ok(plan)
}

async fn subscription_of(user: &User) -> laravel::Result<Subscription> {
    Ok(Subscription::first_where(Subscription::user_id.eq(user.id))
        .await?
        .expect("subscription"))
}

#[laravel::test(app = fake_payments_app)]
async fn a_simulated_subscription_grants_and_cancellation_suspends_access(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let (first, second) = (
        priced_course(&organization, 4900).await?,
        priced_course(&organization, 2900).await?,
    );
    let plan = plan(&organization, &[&first, &second]).await?;
    let learner = User::factory().create().await?;

    app.get(format!("/subscriptions/{}", plan.id))
        .acting_as(&learner)
        .await
        .assert_inertia()
        .component("commerce/Subscribe")
        .equals("plan.interval", "month");
    app.post(format!("/subscriptions/{}", plan.id))
        .acting_as(&learner)
        .await
        .assert_redirect_contains("/subscriptions/simulate/");
    let subscription = subscription_of(&learner).await?;
    assert!(!Enrollment::has_access(learner.id, first.id).await?);

    app.post(format!("/subscriptions/simulate/{}", subscription.id))
        .acting_as(&learner)
        .await
        .assert_redirect_to("/dashboard/billing");
    assert_eq!(subscription_of(&learner).await?.status, SubscriptionStatus::Active);
    for course in [&first, &second] {
        let enrollment = Enrollment::find_for(learner.id, course.id).await?.expect("enrolled");
        assert_eq!(enrollment.method, "subscription");
        assert!(enrollment.status.grants_access());
    }
    let invoice = Payment::first_where(Payment::subscription_id.eq(subscription.id))
        .await?
        .expect("invoice payment");
    assert_eq!(invoice.status, PaymentStatus::Paid);
    assert_eq!(invoice.amount_cents, 1900);

    app.get("/dashboard/billing")
        .acting_as(&learner)
        .await
        .assert_inertia()
        .equals("subscriptions.0.status", "active")
        .equals("subscriptions.0.simulated", true);

    app.delete(format!("/subscriptions/simulate/{}", subscription.id))
        .acting_as(&learner)
        .await
        .assert_redirect();
    assert_eq!(subscription_of(&learner).await?.status, SubscriptionStatus::Canceled);
    assert!(!Enrollment::has_access(learner.id, first.id).await?);
    assert_eq!(
        Enrollment::find_for(learner.id, first.id).await?.expect("kept").status,
        EnrollmentStatus::Suspended
    );

    Ok(())
}

#[laravel::test(app = stripe_app)]
async fn stripe_subscription_events_drive_access(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 4900).await?;
    let plan = plan(&organization, &[&course]).await?;
    let learner = User::factory().create().await?;
    let http = client::fake()
        .with("api.stripe.com/v1/customers", json!({ "id": "cus_sub" }))
        .with(
            "api.stripe.com/v1/checkout/sessions",
            json!({ "id": "cs_sub", "url": "https://checkout.stripe.com/c/pay/cs_sub" }),
        );

    app.post(format!("/subscriptions/{}", plan.id))
        .acting_as(&learner)
        .header("x-inertia", "true")
        .await
        .assert_status(409)
        .assert_header("x-inertia-location", "https://checkout.stripe.com/c/pay/cs_sub");
    http.assert_sent(|request| {
        let data = request.data();
        data["mode"] == "subscription" && data["line_items[0][price_data][recurring][interval]"] == "month"
    });
    let subscription = subscription_of(&learner).await?;
    let metadata = json!({ "subscription_id": subscription.id.to_string(), "user_id": learner.id.to_string() });
    let now = laravel::now().timestamp().as_second();
    let period_end = now + 30 * 86_400;

    deliver(
        &app,
        "checkout.session.completed",
        json!({ "id": "cs_sub", "object": "checkout.session", "mode": "subscription", "subscription": "sub_123", "metadata": metadata }),
        now,
    )
    .await
    .assert_ok();
    deliver(
        &app,
        "customer.subscription.created",
        json!({
            "id": "sub_123", "object": "subscription", "status": "active", "metadata": metadata,
            "items": { "data": [{ "current_period_end": period_end }] },
        }),
        now,
    )
    .await
    .assert_ok();
    assert!(Enrollment::has_access(learner.id, course.id).await?);
    assert_eq!(
        subscription_of(&learner)
            .await?
            .current_period_end
            .map(|end| end.as_second()),
        Some(period_end)
    );

    let invoice = json!({
        "id": "in_1", "object": "invoice", "amount_paid": 1900, "currency": "usd",
        "parent": { "subscription_details": { "subscription": "sub_123", "metadata": metadata } },
    });
    deliver(&app, "invoice.paid", invoice.clone(), now + 1)
        .await
        .assert_ok();
    deliver(&app, "invoice.paid", invoice, now + 1).await.assert_ok();
    assert_eq!(
        Payment::query()
            .filter(Payment::stripe_invoice_id.eq("in_1"))
            .count()
            .await?,
        1
    );

    deliver(
        &app,
        "invoice.payment_failed",
        json!({ "id": "in_2", "object": "invoice", "subscription": "sub_123" }),
        now + 2,
    )
    .await
    .assert_ok();
    assert_eq!(subscription_of(&learner).await?.status, SubscriptionStatus::PastDue);
    assert!(!Enrollment::has_access(learner.id, course.id).await?);

    deliver(
        &app,
        "customer.subscription.updated",
        json!({ "id": "sub_123", "object": "subscription", "status": "active", "metadata": metadata }),
        now + 3,
    )
    .await
    .assert_ok();
    assert!(Enrollment::has_access(learner.id, course.id).await?);

    deliver(
        &app,
        "customer.subscription.updated",
        json!({ "id": "sub_123", "object": "subscription", "status": "past_due", "metadata": metadata }),
        now + 1,
    )
    .await
    .assert_ok();
    assert!(
        Enrollment::has_access(learner.id, course.id).await?,
        "stale events are ignored"
    );

    deliver(
        &app,
        "customer.subscription.deleted",
        json!({ "id": "sub_123", "object": "subscription", "status": "canceled", "metadata": metadata }),
        now + 4,
    )
    .await
    .assert_ok();
    assert_eq!(subscription_of(&learner).await?.status, SubscriptionStatus::Canceled);
    assert!(!Enrollment::has_access(learner.id, course.id).await?);

    Ok(())
}

#[laravel::test(app = fake_payments_app)]
async fn lapsing_never_suspends_purchased_access(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 4900).await?;
    let plan = plan(&organization, &[&course]).await?;
    let learner = User::factory().create().await?;
    app::actions::enrollments::enroll(&learner, &course, "payment").await?;

    app.post(format!("/subscriptions/{}", plan.id))
        .acting_as(&learner)
        .await
        .assert_redirect();
    let subscription = subscription_of(&learner).await?;
    app.post(format!("/subscriptions/simulate/{}", subscription.id))
        .acting_as(&learner)
        .await
        .assert_redirect();
    app.delete(format!("/subscriptions/simulate/{}", subscription.id))
        .acting_as(&learner)
        .await
        .assert_redirect();

    assert!(Enrollment::has_access(learner.id, course.id).await?);

    Ok(())
}

// Affiliates

async fn org_admin(organization: &Organization) -> laravel::Result<User> {
    let admin = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: admin.id,
        role: OrganizationRole::Owner,
    })
    .await?;

    Ok(admin)
}

#[laravel::test]
async fn referral_links_set_a_thirty_day_cookie(app: Application) {
    app.get("/courses?ref=partner-1")
        .await
        .assert_cookie("athenemy_ref", "PARTNER-1");
    app.get("/courses?ref=x").await.assert_cookie_missing("athenemy_ref");
}

#[laravel::test(app = fake_payments_app)]
async fn referred_purchases_earn_commission_in_the_report(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 10_000).await?;
    let admin = org_admin(&organization).await?;
    let organization_id = organization.id.to_string();

    app.post("/dashboard/commerce/affiliates")
        .acting_as(&admin)
        .form([
            ("organization_id", organization_id.as_str()),
            ("name", "Pat Partner"),
            ("code", "pat"),
            ("commission_percent", "25"),
            ("active", "1"),
        ])
        .await
        .assert_redirect();
    let affiliate = Affiliate::first_where(Affiliate::code.eq("PAT"))
        .await?
        .expect("affiliate");

    let buyer = User::factory().create().await?;
    app.post(format!("/courses/{}/checkout", course.slug))
        .acting_as(&buyer)
        .cookie("athenemy_ref", "PAT")
        .form([("coupon_code", "")])
        .await
        .assert_redirect();
    let payment = payment_of(&buyer).await?;
    assert_eq!(payment.affiliate_id, Some(affiliate.id));
    app.post(format!("/checkout/simulate/{}", payment.id))
        .acting_as(&buyer)
        .await
        .assert_redirect();
    assert_eq!(
        Payment::find_or_fail(payment.id).await?.affiliate_commission_cents,
        2500
    );

    let unreferred = User::factory().create().await?;
    app.post(format!("/courses/{}/checkout", course.slug))
        .acting_as(&unreferred)
        .cookie("athenemy_ref", "NOBODY")
        .form([("coupon_code", "")])
        .await
        .assert_redirect();
    assert_eq!(payment_of(&unreferred).await?.affiliate_id, None);

    app.get(format!("/dashboard/commerce?organization={}", organization.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("affiliates.0.code", "PAT")
        .equals("affiliates.0.conversions", 1)
        .equals("affiliates.0.commission_cents", 2500);

    Ok(())
}

#[laravel::test(app = fake_payments_app)]
async fn other_organisations_affiliates_are_not_credited(app: Application) -> laravel::Result<()> {
    let course = priced_course(&organization().await?, 5000).await?;
    create!(Affiliate {
        organization_id: organization().await?.id,
        name: "Elsewhere",
        code: "ELSEWHERE",
        commission_percent: 50,
        active: true,
    })
    .await?;
    let buyer = User::factory().create().await?;

    app.post(format!("/courses/{}/checkout", course.slug))
        .acting_as(&buyer)
        .cookie("athenemy_ref", "ELSEWHERE")
        .form([("coupon_code", "")])
        .await
        .assert_redirect();

    assert_eq!(payment_of(&buyer).await?.affiliate_id, None);

    Ok(())
}

// Funnels

#[laravel::test(app = fake_payments_app)]
async fn an_order_bump_adds_a_course_to_the_purchase(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 5000).await?;
    let add_on = priced_course(&organization, 3000).await?;
    let admin = org_admin(&organization).await?;
    let (course_id, add_on_id) = (course.id.to_string(), add_on.id.to_string());

    app.put("/dashboard/commerce/funnels")
        .acting_as(&admin)
        .form([
            ("course_id", course_id.as_str()),
            ("bump_course_id", add_on_id.as_str()),
            ("bump_price", "15"),
            ("bump_headline", "Add the workbook"),
        ])
        .await
        .assert_redirect();

    let buyer = User::factory().create().await?;
    app.get(format!("/courses/{}/checkout", course.slug))
        .acting_as(&buyer)
        .await
        .assert_inertia()
        .equals("bump.price_cents", 1500)
        .equals("bump.headline", "Add the workbook");

    let mail = mail::fake();
    app.post(format!("/courses/{}/checkout", course.slug))
        .acting_as(&buyer)
        .form([("coupon_code", ""), ("add_bump", "1")])
        .await
        .assert_redirect();
    let payment = payment_of(&buyer).await?;
    assert_eq!(payment.amount_cents, 6500);
    assert_eq!(payment.bump_course_id, Some(add_on.id));
    app.post(format!("/checkout/simulate/{}", payment.id))
        .acting_as(&buyer)
        .await
        .assert_redirect();

    assert!(Enrollment::has_access(buyer.id, course.id).await?);
    assert!(Enrollment::has_access(buyer.id, add_on.id).await?);
    mail.assert_queued_times::<EnrollmentConfirmation>(1);

    Ok(())
}

#[laravel::test(app = fake_payments_app)]
async fn the_upsell_is_offered_after_purchase_and_can_be_bought(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 5000).await?;
    let upsell = priced_course(&organization, 8000).await?;
    create!(CourseFunnel {
        course_id: course.id,
        upsell_course_id: Some(upsell.id),
        upsell_price_cents: Some(4000),
    })
    .await?;
    let buyer = User::factory().create().await?;

    checkout(&app, &buyer, &course, &[("coupon_code", "")])
        .await
        .assert_redirect();
    let payment = payment_of(&buyer).await?;
    app.post(format!("/checkout/simulate/{}", payment.id))
        .acting_as(&buyer)
        .await
        .assert_redirect();
    app.get(format!("/checkout/success?payment={}", payment.id))
        .acting_as(&buyer)
        .await
        .assert_inertia()
        .equals("upsell.price_cents", 4000)
        .equals("upsell.list_price_cents", 8000);

    app.post(format!("/checkout/{}/upsell", payment.id))
        .acting_as(&buyer)
        .await
        .assert_redirect_contains("/checkout/simulate/");
    let upsold = payment_of(&buyer).await?;
    assert_eq!(upsold.upsell_of_payment_id, Some(payment.id));
    assert_eq!(upsold.amount_cents, 4000);
    app.post(format!("/checkout/simulate/{}", upsold.id))
        .acting_as(&buyer)
        .await
        .assert_redirect();
    assert!(Enrollment::has_access(buyer.id, upsell.id).await?);

    app.get(format!("/checkout/success?payment={}", payment.id))
        .acting_as(&buyer)
        .await
        .assert_inertia()
        .equals("upsell", Value::Null);

    Ok(())
}

#[laravel::test(app = fake_payments_app)]
async fn admins_can_create_subscription_plans(app: Application) -> laravel::Result<()> {
    let organization = organization().await?;
    let course = priced_course(&organization, 4900).await?;
    let admin = org_admin(&organization).await?;
    let (organization_id, course_id) = (organization.id.to_string(), course.id.to_string());

    app.post("/dashboard/commerce/plans")
        .acting_as(&admin)
        .form([
            ("organization_id", organization_id.as_str()),
            ("title", "Monthly membership"),
            ("price", "19.00"),
            ("currency", "usd"),
            ("interval", "month"),
            ("status", "published"),
            ("course_ids[]", course_id.as_str()),
        ])
        .await
        .assert_redirect();

    let plan = SubscriptionPlan::first_where(SubscriptionPlan::organization_id.eq(organization.id))
        .await?
        .expect("plan");
    assert_eq!(plan.price_cents, 1900);
    assert_eq!(plan.slug, "monthly-membership");

    app.get(format!("/dashboard/commerce?organization={}", organization.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("plans.0.title", "Monthly membership");

    Ok(())
}
