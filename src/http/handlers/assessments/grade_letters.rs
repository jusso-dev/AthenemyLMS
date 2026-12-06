use laravel::db;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use super::{authorize_manage, gradebook};
use crate::models::{Course, GradeLetter, User};

#[laravel::input]
pub struct Boundary {
    #[validate(required, max_length(16))]
    pub letter: String,
    #[validate(required, min_value(0), max_value(100))]
    pub min_score: i32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct LetterScale {
    #[validate(min_items(1), max_items(20))]
    pub letters: Vec<Boundary>,
}

/// Replaces the course's letter scale. One boundary must start at 0 so every score has a letter.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    course: Course,
    Valid(form): Valid<LetterScale>,
) -> laravel::Result<Redirect> {
    authorize_manage(&user, &course).await?;

    let mut letters = form.letters;
    letters.sort_by_key(|boundary| -boundary.min_score);
    letters
        .iter_mut()
        .for_each(|boundary| boundary.letter = boundary.letter.trim().to_owned());
    if letters.last().is_none_or(|lowest| lowest.min_score != 0) {
        invalid!(letters => "The lowest letter must start at 0%.");
    }
    for pair in letters.windows(2) {
        if pair[0].min_score == pair[1].min_score || pair[0].letter.eq_ignore_ascii_case(&pair[1].letter) {
            invalid!(letters => "Each letter needs its own name and boundary.");
        }
    }
    let mut names: Vec<String> = letters.iter().map(|boundary| boundary.letter.to_lowercase()).collect();
    names.sort();
    names.dedup();
    if names.len() != letters.len() {
        invalid!(letters => "Each letter needs its own name and boundary.");
    }

    db::transaction(async |_| {
        GradeLetter::query()
            .filter(GradeLetter::course_id.eq(course.id))
            .delete()
            .await?;
        for boundary in &letters {
            create!(GradeLetter {
                course_id: course.id,
                letter: &boundary.letter,
                min_score: boundary.min_score,
            })
            .await?;
        }
        Ok(())
    })
    .await?;

    inertia::flash("toast", "Letter grades saved.")?;
    Ok(redirect!(gradebook::show, &course))
}
