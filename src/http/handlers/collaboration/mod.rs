//! Collaborative activities: teacher setup (`activities`, per-kind setup modules) and learner pages.

pub mod activities;
pub mod choices;
pub mod database_entries;
pub mod databases;
pub mod feedback;
pub mod glossaries;
pub mod glossary_entries;
pub mod h5p;
pub mod wikis;
pub mod workshop_setup;
pub mod workshops;

use laravel::inertia;
use laravel::prelude::*;
use serde::Serialize;

use crate::actions::activities::outline::Viewer as OutlineViewer;
use crate::actions::collaboration::Viewer;
use crate::http::handlers::learning::outline::{self, OutlineSection};
use crate::models::{CollaborativeActivity, Course};

/// Course outline and this activity's outline row, for the learner page sidebar.
#[derive(Serialize)]
pub struct Frame {
    pub sections: Vec<OutlineSection>,
    pub completed: bool,
    pub completion_hint: Option<String>,
    pub manage: bool,
}

pub async fn frame(course: &Course, viewer: &Viewer) -> laravel::Result<Frame> {
    let outline_viewer = if viewer.enrolled && !viewer.manages {
        OutlineViewer::Learner(&viewer.user)
    } else {
        OutlineViewer::Staff
    };
    let sections = outline::for_viewer(course, outline_viewer).await?;
    let module_id = viewer.gate.module.as_ref().map(|module| module.id);
    let row = outline::activities(&sections).find(|activity| Some(activity.id) == module_id);

    Ok(Frame {
        completed: row.is_some_and(|row| row.completed),
        completion_hint: row.and_then(|row| row.completion_hint.clone()),
        manage: viewer.manages,
        sections,
    })
}

/// Back to the learner page after a write.
pub fn back_to(course: &Course, activity: &CollaborativeActivity) -> Redirect {
    Redirect::to(crate::actions::collaboration::learner_url(course, activity))
}

pub fn toast(message: impl Into<String>) -> laravel::Result<()> {
    inertia::flash("toast", message.into())?;
    Ok(())
}

/// Turns a domain validation message into a field error on the redirect back.
pub fn field_error(field: &str, message: impl Into<String>) -> laravel::Error {
    let mut errors = laravel::validation::InvalidInput::new();
    errors.add(field, message.into());
    errors.into()
}
