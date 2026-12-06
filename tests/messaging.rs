use app::actions::messaging;
use app::mail::messaging::UnreadMessagesDigest;
use app::models::{Conversation, Course, Enrollment, Message, MessageReport, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{broadcast, mail};

struct Classmates {
    ana: User,
    ben: User,
    course: Course,
}

async fn classmates() -> laravel::Result<Classmates> {
    let course = Course::factory().published().create().await?;
    let ana = User::factory().create().await?;
    let ben = User::factory().create().await?;
    for user in [&ana, &ben] {
        create!(Enrollment {
            user_id: user.id,
            course_id: course.id
        })
        .await?;
    }

    Ok(Classmates { ana, ben, course })
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) -> laravel::Result<()> {
    app.get("/dashboard/messages").await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn classmates_message_each_other_with_unread_counts_and_a_broadcast(app: Application) -> laravel::Result<()> {
    let c = classmates().await?;
    let broadcasts = broadcast::fake();

    app.get("/dashboard/messages")
        .acting_as(&c.ana)
        .await
        .assert_inertia()
        .component("messaging/Index")
        .has("contacts.0.id");
    assert!(
        messaging::contacts(&c.ana, None)
            .await?
            .iter()
            .any(|contact| contact.id == c.ben.id)
    );

    app.post("/dashboard/messages")
        .acting_as(&c.ana)
        .form([("user_ids[]", c.ben.id.to_string())])
        .await
        .assert_redirect();
    let conversation = Conversation::query().first().await?.unwrap();

    app.post(format!("/dashboard/messages/{}/messages", conversation.id))
        .acting_as(&c.ana)
        .form([("body", "Want to study together?")])
        .await
        .assert_redirect();

    let records = broadcasts.broadcast_named("message.sent");
    assert_eq!(records[0].channels, [format!("private-users.{}", c.ben.id)]);

    app.get("/dashboard")
        .acting_as(&c.ben)
        .await
        .assert_inertia()
        .equals("unread_messages", 1);

    app.get(format!("/dashboard/messages/{}", conversation.id))
        .acting_as(&c.ben)
        .await
        .assert_inertia()
        .equals("messages.0.body", "Want to study together?")
        .equals("unread_messages", 0);

    app.post("/dashboard/messages")
        .acting_as(&c.ben)
        .form([("user_ids[]", c.ana.id.to_string())])
        .await
        .assert_redirect_to(format!("/dashboard/messages/{}", conversation.id));

    Ok(())
}

#[laravel::test]
async fn strangers_cannot_message_or_read_conversations(app: Application) -> laravel::Result<()> {
    let c = classmates().await?;
    let stranger = User::factory().create().await?;

    app.post("/dashboard/messages")
        .acting_as(&stranger)
        .form([("user_ids[]", c.ana.id.to_string())])
        .await
        .assert_invalid(&["user_ids"]);

    let conversation = messaging::direct(&c.ana, c.ben.id).await?;
    app.get(format!("/dashboard/messages/{}", conversation.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.post(format!("/dashboard/messages/{}/messages", conversation.id))
        .acting_as(&stranger)
        .form([("body", "hi")])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn group_conversations_need_a_name(app: Application) -> laravel::Result<()> {
    let c = classmates().await?;
    let cara = User::factory().create().await?;
    create!(Enrollment {
        user_id: cara.id,
        course_id: c.course.id
    })
    .await?;

    app.post("/dashboard/messages")
        .acting_as(&c.ana)
        .form([
            ("user_ids[]", c.ben.id.to_string()),
            ("user_ids[]", cara.id.to_string()),
        ])
        .await
        .assert_invalid(&["title"]);

    app.post("/dashboard/messages")
        .acting_as(&c.ana)
        .form([
            ("user_ids[]", c.ben.id.to_string()),
            ("user_ids[]", cara.id.to_string()),
            ("title", "Study group".into()),
        ])
        .await
        .assert_redirect();

    let group = Conversation::query()
        .filter(Conversation::kind.eq("group"))
        .first()
        .await?
        .unwrap();
    assert_eq!(messaging::participant_ids(group.id).await?.len(), 3);

    Ok(())
}

#[laravel::test]
async fn blocking_stops_messages_in_both_directions(app: Application) -> laravel::Result<()> {
    let c = classmates().await?;
    let conversation = messaging::direct(&c.ana, c.ben.id).await?;

    app.post("/dashboard/message-blocks")
        .acting_as(&c.ben)
        .form([("user_id", c.ana.id.to_string())])
        .await
        .assert_redirect();

    app.post(format!("/dashboard/messages/{}/messages", conversation.id))
        .acting_as(&c.ana)
        .form([("body", "hello?")])
        .await
        .assert_forbidden();
    assert!(!messaging::can_message(&c.ben, c.ana.id).await?);
    let contacts = messaging::contacts(&c.ana, None).await?;
    assert!(contacts.iter().all(|contact| contact.id != c.ben.id));

    app.delete(format!("/dashboard/message-blocks/{}", c.ana.id))
        .acting_as(&c.ben)
        .await
        .assert_redirect();
    assert!(messaging::can_message(&c.ana, c.ben.id).await?);

    Ok(())
}

#[laravel::test]
async fn reported_conversations_reach_site_admins_only(app: Application) -> laravel::Result<()> {
    let c = classmates().await?;
    let admin = User::factory().admin().create().await?;
    let mut conversation = messaging::direct(&c.ana, c.ben.id).await?;
    messaging::send(&mut conversation, &c.ana, "Rude message").await?;

    app.post(format!("/dashboard/messages/{}/reports", conversation.id))
        .acting_as(&c.ben)
        .form([("reason", "Harassment"), ("reported_user_id", &c.ana.id.to_string())])
        .await
        .assert_redirect();
    let report = MessageReport::query().first().await?.unwrap();
    assert_eq!(report.reported_user_id, Some(c.ana.id));

    app.get("/dashboard/admin/message-reports")
        .acting_as(&c.ben)
        .await
        .assert_forbidden();
    app.get(format!("/dashboard/admin/message-reports/{}", report.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("messaging/Report")
        .equals("messages.0.body", "Rude message");

    app.put(format!("/dashboard/admin/message-reports/{}", report.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert_eq!(MessageReport::find_or_fail(report.id).await?.status, "resolved");

    Ok(())
}

#[laravel::test]
async fn unread_messages_are_emailed_once_as_a_digest(app: Application) -> laravel::Result<()> {
    let c = classmates().await?;
    let mail = mail::fake();
    let mut conversation = messaging::direct(&c.ana, c.ben.id).await?;
    messaging::send(&mut conversation, &c.ana, "Are you coming to the live session?").await?;

    assert_eq!(messaging::send_digests().await?, 0, "fresh messages wait an hour");

    app.travel(2.hours());
    assert_eq!(messaging::send_digests().await?, 1);
    mail.assert_queued_where::<UnreadMessagesDigest>(|digest| {
        digest.has_to(&c.ben.email) && digest.mailable().lines[0].excerpt.contains("live session")
    });

    assert_eq!(
        messaging::send_digests().await?,
        0,
        "a message is digested at most once"
    );
    assert_eq!(Message::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn the_messages_category_can_mute_digests(app: Application) -> laravel::Result<()> {
    let c = classmates().await?;
    let mail = mail::fake();
    app::actions::automations::preferences::set(c.ben.id, "messages", false, true).await?;
    let mut conversation = messaging::direct(&c.ana, c.ben.id).await?;
    messaging::send(&mut conversation, &c.ana, "ping").await?;

    app.travel(2.hours());
    assert_eq!(messaging::send_digests().await?, 0);
    mail.assert_nothing_sent();

    Ok(())
}
