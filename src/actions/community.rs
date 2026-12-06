//! Discussion follow/mention notifications, unread tracking, cohort-scoped visibility, live
//! session attendance, and recording notices. Each notice is an in-app `notification_deliveries`
//! row plus a queued email recorded alongside it.

use std::collections::BTreeSet;

use laravel::db;
use laravel::mail;
use laravel::model::{create, update};
use serde_json::json;

use crate::actions::social::Membership;
use crate::mail::community::CommunityNotice;
use crate::models::{
    Course, DiscussionPost, DiscussionRead, DiscussionSubscription, DiscussionThread, LiveSession,
    LiveSessionAttendance, NotificationDelivery, User,
};

/// Whether the member may see a thread: course-wide threads are open to everyone in the course,
/// cohort threads only to that cohort's members and course staff.
pub async fn can_see(thread: &DiscussionThread, user: &User, membership: Membership) -> laravel::Result<bool> {
    let Some(cohort_id) = thread.cohort_id else {
        return Ok(true);
    };
    if membership.manager {
        return Ok(true);
    }

    let user_id = user.id;
    Ok(db::query!(
        "SELECT EXISTS (SELECT 1 FROM cohort_memberships WHERE cohort_id = {cohort_id} AND user_id = {user_id})"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false))
}

pub async fn follow(thread: &DiscussionThread, user_id: i64) -> laravel::Result<()> {
    let exists = DiscussionSubscription::query()
        .filter(
            DiscussionSubscription::discussion_thread_id.eq(thread.id) & DiscussionSubscription::user_id.eq(user_id),
        )
        .exists()
        .await?;
    if !exists {
        let created = db::transaction(async |_| {
            create!(DiscussionSubscription {
                discussion_thread_id: thread.id,
                user_id,
            })
            .await
        })
        .await;
        match created {
            Err(error) if !db::is_unique_violation(&error) => return Err(error),
            _ => {}
        }
    }

    Ok(())
}

pub async fn unfollow(thread: &DiscussionThread, user_id: i64) -> laravel::Result<()> {
    DiscussionSubscription::query()
        .filter(
            DiscussionSubscription::discussion_thread_id.eq(thread.id) & DiscussionSubscription::user_id.eq(user_id),
        )
        .delete()
        .await?;

    Ok(())
}

pub async fn is_following(thread: &DiscussionThread, user_id: i64) -> laravel::Result<bool> {
    DiscussionSubscription::query()
        .filter(
            DiscussionSubscription::discussion_thread_id.eq(thread.id) & DiscussionSubscription::user_id.eq(user_id),
        )
        .exists()
        .await
}

/// Records that the user has read the thread up to now.
pub async fn mark_read(thread: &DiscussionThread, user_id: i64) -> laravel::Result<()> {
    let thread_id = thread.id;
    let now = laravel::now().timestamp();
    db::query!(
        "INSERT INTO discussion_reads (discussion_thread_id, user_id, last_read_at)
         VALUES ({thread_id}, {user_id}, {now})
         ON CONFLICT (discussion_thread_id, user_id) DO UPDATE SET last_read_at = EXCLUDED.last_read_at"
    )
    .statement()
    .await?;

    Ok(())
}

pub async fn last_read(thread: &DiscussionThread, user_id: i64) -> laravel::Result<Option<laravel::time::Timestamp>> {
    Ok(DiscussionRead::query()
        .filter(DiscussionRead::discussion_thread_id.eq(thread.id) & DiscussionRead::user_id.eq(user_id))
        .first()
        .await?
        .map(|read| read.last_read_at))
}

/// Tells followers about a new post and anyone @mentioned in it, skipping the author and anyone
/// who can no longer see the thread. Mentions match a course member's name or email local part.
pub async fn notify_post(
    course: &Course,
    thread: &DiscussionThread,
    post: &DiscussionPost,
    author: &User,
) -> laravel::Result<()> {
    let mentioned = mentioned_members(course, thread, &post.body).await?;
    let followers = DiscussionSubscription::query()
        .filter(DiscussionSubscription::discussion_thread_id.eq(thread.id))
        .pluck(DiscussionSubscription::user_id)
        .await?;

    let url = format!("/learn/{}/discussions/{}#post-{}", course.slug, thread.id, post.id);
    let excerpt = excerpt(&post.body);

    for user in &mentioned {
        if user.id == author.id {
            continue;
        }
        notify(
            course,
            user,
            Notice {
                template: "discussion_mention",
                key: format!("discussion_mention:{}:{}", post.id, user.id),
                subject: format!("{} mentioned you in \"{}\"", author.name, thread.title),
                body: format!("{} mentioned you in a discussion in {}.", author.name, course.title),
                excerpt: Some(excerpt.clone()),
                action_label: "View the discussion",
                url: url.clone(),
            },
        )
        .await?;
    }

    let mentioned_ids: BTreeSet<i64> = mentioned.iter().map(|user| user.id).collect();
    let recipients = User::query().filter(User::id.is_in(followers)).get().await?;
    for user in recipients {
        if user.id == author.id || mentioned_ids.contains(&user.id) {
            continue;
        }
        let membership = Membership::of(&user, course).await?;
        if !membership.can_participate() || !can_see(thread, &user, membership).await? {
            continue;
        }
        notify(
            course,
            &user,
            Notice {
                template: "discussion_reply",
                key: format!("discussion_reply:{}:{}", post.id, user.id),
                subject: format!("New reply in \"{}\"", thread.title),
                body: format!(
                    "{} replied to a discussion you follow in {}.",
                    author.name, course.title
                ),
                excerpt: Some(excerpt.clone()),
                action_label: "Read the reply",
                url: url.clone(),
            },
        )
        .await?;
    }

    Ok(())
}

/// Tells everyone who can attend a session that its recording is ready.
pub async fn notify_recording(course: &Course, session: &LiveSession) -> laravel::Result<()> {
    let course_id = course.id;
    let cohort_id = session.cohort_id;
    let user_ids = db::query!(
        "SELECT e.user_id FROM enrollments e
         WHERE e.course_id = {course_id} AND e.status IN ('active', 'completed')
           AND ({cohort_id}::bigint IS NULL OR EXISTS (
               SELECT 1 FROM cohort_memberships m WHERE m.cohort_id = {cohort_id} AND m.user_id = e.user_id))"
    )
    .select_as::<i64>()
    .await?;

    let url = format!("/learn/{}/live-sessions", course.slug);
    for user in User::query().filter(User::id.is_in(user_ids)).get().await? {
        notify(
            course,
            &user,
            Notice {
                template: "recording_published",
                key: format!("recording_published:{}:{}", session.id, user.id),
                subject: format!("Recording available: {}", session.title),
                body: format!(
                    "The recording of \"{}\" in {} is ready to watch.",
                    session.title, course.title
                ),
                excerpt: None,
                action_label: "Watch the recording",
                url: url.clone(),
            },
        )
        .await?;
    }

    Ok(())
}

/// Records that a learner opened the session's join link.
pub async fn record_join(session: &LiveSession, user_id: i64) -> laravel::Result<()> {
    let session_id = session.id;
    let now = laravel::now().timestamp();
    db::query!(
        "INSERT INTO live_session_attendances (live_session_id, user_id, joined_at, attended, created_at, updated_at)
         VALUES ({session_id}, {user_id}, {now}, true, {now}, {now})
         ON CONFLICT (live_session_id, user_id) DO UPDATE
         SET joined_at = COALESCE(live_session_attendances.joined_at, EXCLUDED.joined_at),
             attended = true, updated_at = EXCLUDED.updated_at"
    )
    .statement()
    .await?;

    Ok(())
}

/// A teacher marks a learner present or absent, overriding what the join link recorded.
pub async fn mark_attendance(
    session: &LiveSession,
    user_id: i64,
    attended: bool,
    teacher: &User,
) -> laravel::Result<LiveSessionAttendance> {
    let existing = LiveSessionAttendance::query()
        .filter(LiveSessionAttendance::live_session_id.eq(session.id) & LiveSessionAttendance::user_id.eq(user_id))
        .first()
        .await?;

    match existing {
        Some(mut attendance) => {
            update!(attendance {
                attended,
                marked_by_id: teacher.id
            })
            .await?;
            Ok(attendance)
        }
        None => {
            create!(LiveSessionAttendance {
                live_session_id: session.id,
                user_id,
                attended,
                marked_by_id: teacher.id,
            })
            .await
        }
    }
}

struct Notice {
    template: &'static str,
    key: String,
    subject: String,
    body: String,
    excerpt: Option<String>,
    action_label: &'static str,
    url: String,
}

/// Writes the in-app notice and an email delivery row, then queues the email. The idempotency
/// key makes a retried request notify once...
async fn notify(course: &Course, user: &User, notice: Notice) -> laravel::Result<()> {
    let in_app_key = format!("{}:in_app", notice.key);
    if NotificationDelivery::query()
        .filter(NotificationDelivery::idempotency_key.eq(&in_app_key))
        .exists()
        .await?
    {
        return Ok(());
    }

    let metadata = json!({ "url": notice.url, "course_id": course.id, "event_type": notice.template });
    let now = laravel::now();
    create!(NotificationDelivery {
        organization_id: course.organization_id,
        user_id: user.id,
        channel: "in_app",
        recipient: format!("user:{}", user.id),
        template: notice.template,
        subject: &notice.subject,
        status: "sent",
        metadata: metadata.clone(),
        idempotency_key: &in_app_key,
        sent_at: now,
    })
    .await?;
    create!(NotificationDelivery {
        organization_id: course.organization_id,
        user_id: user.id,
        channel: "email",
        recipient: &user.email,
        template: notice.template,
        subject: &notice.subject,
        status: "queued",
        metadata,
        idempotency_key: format!("{}:email", notice.key),
    })
    .await?;

    let app_url = laravel::config().app.url.trim_end_matches('/').to_owned();
    mail::to(user)
        .queue(CommunityNotice {
            subject: notice.subject.clone(),
            heading: notice.subject,
            recipient_name: user.name.clone(),
            course_title: course.title.clone(),
            body: notice.body,
            excerpt: notice.excerpt,
            action_label: notice.action_label.to_owned(),
            action_url: format!("{app_url}{}", notice.url),
        })
        .await?;

    Ok(())
}

/// Course members named with `@handle`, where a handle is a name without spaces or an email's
/// local part, compared case-insensitively. Cohort threads only mention people who can see them.
async fn mentioned_members(course: &Course, thread: &DiscussionThread, body: &str) -> laravel::Result<Vec<User>> {
    let handles = mention_handles(body);
    if handles.is_empty() {
        return Ok(Vec::new());
    }

    let course_id = course.id;
    let instructor_id = course.instructor_id;
    let candidates = db::query!(
        "SELECT u.id FROM users u
         WHERE u.id = {instructor_id}
            OR EXISTS (SELECT 1 FROM enrollments e WHERE e.course_id = {course_id} AND e.user_id = u.id
                       AND e.status IN ('active', 'completed'))"
    )
    .select_as::<i64>()
    .await?;

    let mut mentioned = Vec::new();
    for user in User::query().filter(User::id.is_in(candidates)).get().await? {
        let name = user.name.replace(char::is_whitespace, "").to_lowercase();
        let local = user.email.split('@').next().unwrap_or_default().to_lowercase();
        if !handles.contains(&name) && !handles.contains(&local) {
            continue;
        }
        let membership = Membership::of(&user, course).await?;
        if can_see(thread, &user, membership).await? {
            mentioned.push(user);
        }
    }

    Ok(mentioned)
}

pub fn mention_handles(body: &str) -> BTreeSet<String> {
    let mut handles = BTreeSet::new();
    let mut previous: Option<char> = None;

    for (index, character) in body.char_indices() {
        let starts = character == '@' && previous.is_none_or(|c| !c.is_alphanumeric());
        previous = Some(character);
        if !starts {
            continue;
        }
        let rest = &body[index + 1..];
        let handle: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
            .collect();
        let handle = handle.trim_end_matches(['.', '-']).to_lowercase();
        if !handle.is_empty() {
            handles.insert(handle);
        }
    }

    handles
}

fn excerpt(body: &str) -> String {
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() > 200 {
        format!("{}…", flat.chars().take(200).collect::<String>())
    } else {
        flat
    }
}

#[cfg(test)]
mod tests {
    use super::mention_handles;

    #[test]
    fn mentions_ignore_emails_and_trailing_punctuation() {
        let handles = mention_handles("Thanks @SamStudent. Ping @iris.instructor, not me@example.com");

        assert!(handles.contains("samstudent"));
        assert!(handles.contains("iris.instructor"));
        assert!(!handles.contains("example.com"));
    }
}
