use app::actions::groups as group_actions;
use app::models::{
    Course, CourseGroup, CourseGroupMember, CourseGrouping, CourseGroupingGroup, DiscussionThread, Enrollment,
    LearningEvent, Organization, OrganizationMembership, OrganizationRole, User,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

struct Fixture {
    teacher: User,
    course: Course,
}

async fn setup() -> laravel::Result<Fixture> {
    let teacher = User::factory().instructor().create().await?;
    let course = create!(Course::factory().published() { instructor: &teacher }).await?;
    Ok(Fixture { teacher, course })
}

async fn learner(course: &Course, name: &str) -> laravel::Result<User> {
    let user = create!(User::factory() { name, email: format!("{}@example.test", name.to_lowercase()) }).await?;
    create!(Enrollment {
        user_id: user.id,
        course_id: course.id
    })
    .await?;
    Ok(user)
}

async fn group(course: &Course, name: &str, members: &[&User]) -> laravel::Result<CourseGroup> {
    let group = create!(CourseGroup {
        course_id: course.id,
        name
    })
    .await?;
    for member in members {
        create!(CourseGroupMember {
            course_group_id: group.id,
            user_id: member.id
        })
        .await?;
    }
    Ok(group)
}

async fn separate(course: &Course) -> laravel::Result<Course> {
    let mut course = course.clone();
    update!(course { group_mode: "separate" }).await?;
    Ok(course)
}

fn base(course: &Course) -> String {
    format!("/dashboard/courses/{}", course.slug)
}

#[laravel::test]
async fn teachers_create_groups_and_add_enrolled_members(app: Application) -> laravel::Result<()> {
    let fixture = setup().await?;
    let ana = learner(&fixture.course, "Ana").await?;
    let outsider = User::factory().create().await?;

    app.post(format!("{}/groups", base(&fixture.course)))
        .acting_as(&fixture.teacher)
        .form([("name", "Blue")])
        .await
        .assert_redirect();
    app.post(format!("{}/groups", base(&fixture.course)))
        .acting_as(&fixture.teacher)
        .form([("name", "Blue")])
        .await
        .assert_invalid(&["name"]);
    let blue = CourseGroup::query().first_or_fail().await?;

    let members = format!("{}/groups/{}/members", base(&fixture.course), blue.id);
    app.post(&members)
        .acting_as(&fixture.teacher)
        .form([("user_id", ana.id.to_string().as_str())])
        .await
        .assert_redirect();
    app.post(&members)
        .acting_as(&fixture.teacher)
        .form([("user_id", outsider.id.to_string().as_str())])
        .await
        .assert_invalid(&["user_id"]);
    app.assert_database_count("course_group_members", 1).await;
    assert_eq!(
        LearningEvent::query()
            .filter(LearningEvent::kind.eq("group.member_added"))
            .count()
            .await?,
        1
    );

    app.post(&members)
        .acting_as(&ana)
        .form([("user_id", ana.id.to_string().as_str())])
        .await
        .assert_not_found();

    let other = setup().await?;
    app.post(format!("{}/groups/{}/members", base(&other.course), blue.id))
        .acting_as(&other.teacher)
        .form([("user_id", ana.id.to_string().as_str())])
        .await
        .assert_not_found();

    app.delete(format!("{members}/{}", ana.id))
        .acting_as(&fixture.teacher)
        .await
        .assert_redirect();
    app.assert_database_count("course_group_members", 0).await;

    Ok(())
}

#[laravel::test]
async fn auto_create_spreads_learners_and_csv_import_creates_groups(app: Application) -> laravel::Result<()> {
    let fixture = setup().await?;
    for name in ["Ana", "Ben", "Cy", "Dee", "Eve"] {
        learner(&fixture.course, name).await?;
    }

    app.post(format!("{}/groups/auto", base(&fixture.course)))
        .acting_as(&fixture.teacher)
        .form([
            ("prefix", "Team"),
            ("split", "size"),
            ("number", "2"),
            ("ungrouped_only", "1"),
        ])
        .await
        .assert_redirect();
    let groups = CourseGroup::query()
        .filter(CourseGroup::course_id.eq(fixture.course.id))
        .order_by(CourseGroup::name)
        .get()
        .await?;
    assert_eq!(
        groups.iter().map(|group| group.name.as_str()).collect::<Vec<_>>(),
        vec!["Team 1", "Team 2", "Team 3"]
    );
    app.assert_database_count("course_group_members", 5).await;

    app.post(format!("{}/groups/auto", base(&fixture.course)))
        .acting_as(&fixture.teacher)
        .form([
            ("prefix", "Team"),
            ("split", "count"),
            ("number", "2"),
            ("ungrouped_only", "1"),
        ])
        .await
        .assert_redirect();
    assert_eq!(CourseGroup::query().count().await?, 3, "everyone is grouped already");

    let unenrolled = create!(User::factory() { email: "zed@example.test" }).await?;
    app.post(format!("{}/groups/import", base(&fixture.course)))
        .acting_as(&fixture.teacher)
        .form([(
            "csv",
            format!(
                "email,group\nana@example.test,Red\nBEN@example.test,Red\n{},Red\nnobody@example.test,Red",
                unenrolled.email
            )
            .as_str(),
        )])
        .await
        .assert_redirect();
    let red = CourseGroup::query()
        .filter(CourseGroup::name.eq("Red"))
        .first_or_fail()
        .await?;
    assert_eq!(
        CourseGroupMember::query()
            .filter(CourseGroupMember::course_group_id.eq(red.id))
            .count()
            .await?,
        2
    );

    Ok(())
}

#[laravel::test]
async fn groupings_only_accept_the_courses_groups(app: Application) -> laravel::Result<()> {
    let fixture = setup().await?;
    let other = setup().await?;
    let blue = group(&fixture.course, "Blue", &[]).await?;
    let green = group(&fixture.course, "Green", &[]).await?;
    let theirs = group(&other.course, "Theirs", &[]).await?;

    app.post(format!("{}/groupings", base(&fixture.course)))
        .acting_as(&fixture.teacher)
        .form([("name", "Mornings"), ("groups[]", theirs.id.to_string().as_str())])
        .await
        .assert_invalid(&["groups"]);
    app.post(format!("{}/groupings", base(&fixture.course)))
        .acting_as(&fixture.teacher)
        .form([
            ("name", "Mornings"),
            ("groups[]", blue.id.to_string().as_str()),
            ("groups[]", green.id.to_string().as_str()),
        ])
        .await
        .assert_redirect();

    let grouping = CourseGrouping::query().first_or_fail().await?;
    assert_eq!(
        CourseGroupingGroup::query()
            .filter(CourseGroupingGroup::course_grouping_id.eq(grouping.id))
            .count()
            .await?,
        2
    );

    Ok(())
}

#[laravel::test]
async fn separate_groups_isolate_discussions(app: Application) -> laravel::Result<()> {
    let fixture = setup().await?;
    let course = separate(&fixture.course).await?;
    let ana = learner(&course, "Ana").await?;
    let ben = learner(&course, "Ben").await?;
    let blue = group(&course, "Blue", &[&ana]).await?;
    let red = group(&course, "Red", &[&ben]).await?;
    let discussions = format!("/learn/{}/discussions", course.slug);

    app.post(&discussions)
        .acting_as(&ana)
        .form([("title", "Blue plans"), ("body", "Only for blue")])
        .await
        .assert_redirect();
    let blue_thread = DiscussionThread::query().first_or_fail().await?;
    assert_eq!(
        blue_thread.group_id,
        Some(blue.id),
        "a single-group learner posts in their group"
    );

    app.post(&discussions)
        .acting_as(&ana)
        .form([
            ("title", "Sneaky"),
            ("body", "into red"),
            ("group_id", red.id.to_string().as_str()),
        ])
        .await
        .assert_invalid(&["group_id"]);

    app.get(&discussions)
        .acting_as(&ben)
        .await
        .assert_inertia()
        .has_count("threads", 0);
    app.get(format!("{discussions}/{}", blue_thread.id))
        .acting_as(&ben)
        .await
        .assert_not_found();
    app.post(format!("{discussions}/{}/posts", blue_thread.id))
        .acting_as(&ben)
        .form([("body", "let me in")])
        .await
        .assert_not_found();
    app.get(format!("{discussions}?group={}", blue.id))
        .acting_as(&ben)
        .await
        .assert_inertia()
        .has_count("threads", 0);

    app.get(&discussions)
        .acting_as(&ana)
        .await
        .assert_inertia()
        .has_count("threads", 1)
        .equals("threads.0.group_name", "Blue");
    app.get(&discussions)
        .acting_as(&fixture.teacher)
        .await
        .assert_inertia()
        .has_count("threads", 0);

    let ungrouped = learner(&course, "Cy").await?;
    app.post(&discussions)
        .acting_as(&ungrouped)
        .form([("title", "Hello"), ("body", "anyone?")])
        .await
        .assert_invalid(&["group_id"]);

    Ok(())
}

#[laravel::test]
async fn visible_groups_let_learners_read_but_only_post_in_their_own(app: Application) -> laravel::Result<()> {
    let fixture = setup().await?;
    let mut course = fixture.course.clone();
    update!(course { group_mode: "visible" }).await?;
    let ana = learner(&course, "Ana").await?;
    let ben = learner(&course, "Ben").await?;
    group(&course, "Blue", &[&ana]).await?;
    group(&course, "Red", &[&ben]).await?;
    let discussions = format!("/learn/{}/discussions", course.slug);

    app.post(&discussions)
        .acting_as(&ana)
        .form([("title", "Blue plans"), ("body", "Open to read")])
        .await
        .assert_redirect();
    let thread = DiscussionThread::query().first_or_fail().await?;

    app.get(format!("{discussions}/{}", thread.id))
        .acting_as(&ben)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("can_reply", false);
    app.post(format!("{discussions}/{}/posts", thread.id))
        .acting_as(&ben)
        .form([("body", "reply")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn org_course_managers_see_every_group_but_course_teachers_only_theirs(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let fixture = setup().await?;
    let mut course = separate(&fixture.course).await?;
    update!(course {
        organization_id: organization.id
    })
    .await?;
    let ana = learner(&course, "Ana").await?;
    let ben = learner(&course, "Ben").await?;
    group(&course, "Blue", &[&ana, &fixture.teacher]).await?;
    group(&course, "Red", &[&ben]).await?;

    let admin = User::factory().create().await?;
    create!(OrganizationMembership {
        organization_id: organization.id,
        user_id: admin.id,
        role: OrganizationRole::Admin
    })
    .await?;

    let participants = format!("{}/participants", base(&course));
    app.get(&participants)
        .acting_as(&fixture.teacher)
        .await
        .assert_inertia()
        .has_count("participants.data", 1)
        .equals("participants.data.0.name", "Ana")
        .has_count("groups", 1);
    app.get(&participants)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("participants.data", 2)
        .has_count("groups", 2);

    app.get(format!("{}/gradebook", base(&course)))
        .acting_as(&fixture.teacher)
        .await
        .assert_inertia()
        .has_count("rows.data", 1);
    app.get(format!("{}/completion-report", base(&course)))
        .acting_as(&fixture.teacher)
        .await
        .assert_inertia()
        .has_count("rows", 1);
    app.get(format!("{}/completion-report", base(&course)))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("rows", 2);

    let red = CourseGroup::query()
        .filter(CourseGroup::name.eq("Red"))
        .first_or_fail()
        .await?;
    app.get(format!("{participants}?group={}", red.id))
        .acting_as(&fixture.teacher)
        .await
        .assert_inertia()
        .has_count("participants.data", 0);
    app.get(format!("{participants}?group={}", red.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("participants.data", 1);

    Ok(())
}

#[laravel::test]
async fn the_course_group_mode_can_be_forced(app: Application) -> laravel::Result<()> {
    let fixture = setup().await?;
    app.put(format!("{}/group-mode", base(&fixture.course)))
        .acting_as(&fixture.teacher)
        .form([("group_mode", "separate"), ("group_mode_forced", "1")])
        .await
        .assert_redirect();
    app.put(format!("{}/group-mode", base(&fixture.course)))
        .acting_as(&fixture.teacher)
        .form([("group_mode", "everyone")])
        .await
        .assert_invalid(&["group_mode"]);

    let course = Course::find_or_fail(fixture.course.id).await?;
    assert_eq!(course.group_mode, "separate");
    assert!(course.group_mode_forced);
    assert_eq!(
        group_actions::effective_mode(&course, None),
        group_actions::GroupMode::Separate
    );

    app.get(format!("{}/groups", base(&course)))
        .acting_as(&fixture.teacher)
        .await
        .assert_ok()
        .assert_inertia()
        .component("course_structure/Groups");

    Ok(())
}
