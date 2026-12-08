use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Course, User};

#[model]
pub struct CourseSection {
    pub id: i64,
    pub course_id: i64,
    pub title: String,
    pub summary: Option<String>,
    #[default]
    pub position: i32,
    #[default]
    pub visible: bool,
    pub restrictions: Option<serde_json::Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub course: BelongsTo<Course>,
    #[has_many(foreign_key = "section_id")]
    pub lessons: HasMany<Lesson>,
}

#[model]
pub struct Lesson {
    pub id: i64,
    pub section_id: i64,
    pub title: String,
    pub slug: String,
    pub content: Option<String>,
    pub video_url: Option<String>,
    pub video_provider: Option<String>,
    pub video_asset_key: Option<String>,
    pub video_mime_type: Option<String>,
    pub video_bytes: Option<i64>,
    #[default]
    pub duration_minutes: i32,
    #[default]
    pub preview: bool,
    #[default]
    pub visible: bool,
    #[default]
    pub position: i32,
    pub available_from: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "section_id")]
    pub section: BelongsTo<CourseSection>,
    #[has_many]
    pub resources: HasMany<LessonResource>,
}

#[model]
pub struct LessonResource {
    pub id: i64,
    pub lesson_id: i64,
    pub title: String,
    pub file_url: String,
    pub file_key: Option<String>,
    pub file_type: Option<String>,
    pub file_size: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "lesson_progress")]
pub struct LessonProgress {
    pub id: i64,
    pub user_id: i64,
    pub lesson_id: i64,
    pub completed_at: Option<Timestamp>,
    #[default]
    pub last_seen_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub lesson: BelongsTo<Lesson>,
}

#[factory(CourseSection)]
pub struct CourseSectionFactory;

impl CourseSectionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<CourseSection> {
        create!(CourseSection {
            course: Course::factory(),
            title: fake.sentence(),
        })
    }
}

#[factory(Lesson)]
pub struct LessonFactory;

impl LessonFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Lesson> {
        create!(Lesson {
            section: CourseSection::factory(),
            title: fake.sentence(),
            slug: fake.unique().slug(),
            content: fake.paragraph(),
        })
    }
}
