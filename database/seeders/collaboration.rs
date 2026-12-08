use laravel::model::create;
use serde_json::json;

use crate::actions::collaboration::{self, NewActivity, choice, database, feedback, glossary, h5p, wiki, workshop};
use crate::models::{
    ChoiceOption, CollaborativeActivity, Course, CourseSection, DatabaseField, GlossaryCategory, User,
    WorkshopCriterion,
};

/// One demo of each collaborative activity in "Foundations of Learning Design", in a section of
/// their own at the end of the course.
pub async fn collaboration() -> laravel::Result<()> {
    let Some(course) = Course::query()
        .filter(Course::slug.eq("learning-design-foundations"))
        .first()
        .await?
    else {
        return Ok(());
    };
    let Some(teacher) = User::find(course.instructor_id).await? else {
        return Ok(());
    };
    let position = CourseSection::query()
        .filter(CourseSection::course_id.eq(course.id))
        .count()
        .await? as i32;
    let section = create!(CourseSection {
        course_id: course.id,
        title: "Work together",
        summary: "Peer review, a shared glossary and wiki, quick polls and surveys, and an interactive check.",
        position,
    })
    .await?;
    let new = |kind, title, intro: &str, settings| NewActivity {
        kind,
        title,
        intro: Some(intro.to_owned()),
        section: &section,
        settings,
    };

    let workshop_settings = workshop::Settings {
        phase: "submission".to_owned(),
        reviewers: 2,
        instructions_submission: Some(
            "Write three learning outcomes for a short course you'd like to teach.".to_owned(),
        ),
        instructions_assessment: Some(
            "Score each outcome set against the criteria and explain one improvement.".to_owned(),
        ),
        ..workshop::Settings::default()
    };
    let peer = collaboration::create(
        &teacher,
        &course,
        new(
            "workshop",
            "Peer review: learning outcomes",
            "Draft outcomes, then review two classmates' drafts.",
            CollaborativeActivity::with_settings(&workshop_settings),
        ),
    )
    .await?;
    for (position, (description, weight)) in [
        ("Outcomes are observable and measurable", 2),
        ("Outcomes match the learners' level", 1),
    ]
    .into_iter()
    .enumerate()
    {
        create!(WorkshopCriterion {
            activity_id: peer.id,
            description,
            max_score: 10,
            weight,
            levels: json!([]),
            position: position as i32,
        })
        .await?;
    }

    let terms = collaboration::create(
        &teacher,
        &course,
        new(
            "glossary",
            "Learning design glossary",
            "Key terms from the course. Terms are linked wherever they appear in lessons.",
            CollaborativeActivity::with_settings(&glossary::Settings {
                auto_link: true,
                allow_ratings: true,
                ..glossary::Settings::default()
            }),
        ),
    )
    .await?;
    let category = create!(GlossaryCategory {
        activity_id: terms.id,
        name: "Assessment",
    })
    .await?;
    for (concept, definition, aliases, categorised) in [
        (
            "Learning outcome",
            "A statement of what a learner can **do** after the learning, written so it can be observed.",
            vec!["learning outcomes"],
            false,
        ),
        (
            "Rubric",
            "A scoring guide that describes levels of quality for each criterion.",
            vec!["rubrics", "scoring guide"],
            true,
        ),
        (
            "Formative assessment",
            "Low-stakes checks during learning that shape what happens next.",
            vec![],
            true,
        ),
    ] {
        glossary::add_entry(
            &course,
            &terms,
            &teacher,
            true,
            glossary::NewEntry {
                concept: concept.to_owned(),
                definition: definition.to_owned(),
                aliases: aliases.into_iter().map(str::to_owned).collect(),
                category_ids: if categorised { vec![category.id] } else { Vec::new() },
            },
        )
        .await?;
    }

    let notes = collaboration::create(
        &teacher,
        &course,
        new(
            "wiki",
            "Course design wiki",
            "Build a shared guide. Link pages with [[Page title]].",
            CollaborativeActivity::with_settings(&wiki::Settings::default()),
        ),
    )
    .await?;
    let subwiki = wiki::subwiki(notes.id, 0, 0).await?;
    let mut home = wiki::create_page(&subwiki, "Home").await?;
    wiki::save(
        &course,
        &notes,
        &mut home,
        &teacher,
        "Welcome to our shared guide.\n\n- Start with [[Writing outcomes]]\n- Then add your tips to [[Choosing activities]]",
        0,
        Some("First version".to_owned()),
    )
    .await?
    .ok();

    let poll = collaboration::create(
        &teacher,
        &course,
        new(
            "choice",
            "Which format suits you best?",
            "Pick the session format you'd prefer for the live workshop.",
            CollaborativeActivity::with_settings(&choice::Settings::default()),
        ),
    )
    .await?;
    for (position, text) in ["Morning live session", "Evening live session", "Recorded only"]
        .into_iter()
        .enumerate()
    {
        create!(ChoiceOption {
            activity_id: poll.id,
            text,
            position: position as i32,
        })
        .await?;
    }

    let survey = collaboration::create(
        &teacher,
        &course,
        new(
            "feedback",
            "Course feedback",
            "Tell us how the course is going. Responses are anonymous.",
            CollaborativeActivity::with_settings(&feedback::Settings::default()),
        ),
    )
    .await?;
    feedback::add_question(
        &survey,
        "info",
        "Your answers help us improve the next cohort.",
        Vec::new(),
        false,
    )
    .await?;
    feedback::add_question(
        &survey,
        "rating",
        "How useful has the course been so far?",
        vec!["5".to_owned()],
        true,
    )
    .await?;
    feedback::add_question(
        &survey,
        "multiple_choice",
        "How much time do you spend each week?",
        vec![
            "Under 1 hour".to_owned(),
            "1–3 hours".to_owned(),
            "More than 3 hours".to_owned(),
        ],
        false,
    )
    .await?;
    feedback::add_question(&survey, "long_text", "What should we change?", Vec::new(), false).await?;

    let library = collaboration::create(
        &teacher,
        &course,
        new(
            "database",
            "Activity idea bank",
            "Share an activity idea other designers can reuse.",
            CollaborativeActivity::with_settings(&database::Settings::default()),
        ),
    )
    .await?;
    for (position, (name, kind, options, required)) in [
        ("Idea", "text", json!([]), true),
        (
            "Activity type",
            "menu",
            json!(["Discussion", "Simulation", "Quiz", "Project"]),
            true,
        ),
        ("Minutes", "number", json!([]), false),
        ("Example link", "url", json!([]), false),
    ]
    .into_iter()
    .enumerate()
    {
        create!(DatabaseField {
            activity_id: library.id,
            name,
            kind,
            required,
            options,
            position: position as i32,
        })
        .await?;
    }

    let mut interactive = collaboration::create(
        &teacher,
        &course,
        new(
            "h5p",
            "Quick check: learning outcomes",
            "A one-question interactive check.",
            CollaborativeActivity::with_settings(&h5p::Settings::default()),
        ),
    )
    .await?;
    let sample = laravel::config()
        .app
        .base_path
        .join("database/fixtures/h5p/quick-check.h5p");
    if let Err(message) = h5p::import(&mut interactive, &sample).await? {
        tracing::warn!(%message, "sample H5P package was not imported");
    }

    Ok(())
}
