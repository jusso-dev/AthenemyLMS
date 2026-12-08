use laravel::db::seeder;
use laravel::model::create;

use crate::actions;
use crate::models::{Course, CourseCategory, CourseSection, CourseStatus, Lesson, LessonResource, User};

struct SeedLesson {
    title: &'static str,
    minutes: i32,
    preview: bool,
    video: Option<&'static str>,
    content: &'static str,
}

struct SeedSection {
    title: &'static str,
    summary: &'static str,
    lessons: &'static [SeedLesson],
}

struct SeedCourse {
    title: &'static str,
    slug: &'static str,
    subtitle: &'static str,
    description: &'static str,
    category: &'static str,
    level: &'static str,
    price_cents: i32,
    enrollment_key: Option<&'static str>,
    sections: &'static [SeedSection],
}

#[seeder]
pub async fn catalog() -> laravel::Result<()> {
    let instructor = User::query()
        .filter(User::email.eq("instructor@athenemy.test"))
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("run the default seeder first: instructor@athenemy.test is missing"))?;

    let mut courses = Vec::new();
    for seed in COURSES {
        courses.push(seed_course(&instructor, seed).await?);
    }

    if let Some(student) = User::query()
        .filter(User::email.eq("student@athenemy.test"))
        .first()
        .await?
    {
        for course in courses
            .iter()
            .filter(|course| ["learning-design-foundations", "writing-for-the-web"].contains(&course.slug.as_str()))
        {
            actions::enrollments::enroll(&student, course, "self").await?;
        }
    }

    Ok(())
}

async fn seed_course(instructor: &User, seed: &SeedCourse) -> laravel::Result<Course> {
    if let Some(existing) = Course::query().filter(Course::slug.eq(seed.slug)).first().await? {
        return Ok(existing);
    }

    let category = CourseCategory::first_or_create(
        CourseCategory::organization_id.is_null() & CourseCategory::slug.eq(slugify(seed.category)),
        create!(CourseCategory {
            name: seed.category,
            slug: slugify(seed.category),
            ..
        }),
    )
    .await?;

    let duration: i32 = seed
        .sections
        .iter()
        .flat_map(|section| section.lessons)
        .map(|lesson| lesson.minutes)
        .sum();
    let course = create!(Course {
        instructor,
        category_id: category.id,
        title: seed.title,
        slug: seed.slug,
        subtitle: seed.subtitle,
        description: seed.description,
        level: seed.level,
        price_cents: seed.price_cents,
        currency: "usd",
        status: CourseStatus::Published,
        published_at: laravel::now(),
        duration_minutes: duration,
        enrollment_key: seed.enrollment_key,
    })
    .await?;

    for (section_position, section) in seed.sections.iter().enumerate() {
        let created = create!(CourseSection {
            course: &course,
            title: section.title,
            summary: section.summary,
            position: section_position as i32,
        })
        .await?;

        for (position, lesson) in section.lessons.iter().enumerate() {
            let lesson_row = create!(Lesson {
                section: &created,
                title: lesson.title,
                slug: slugify(lesson.title),
                content: lesson.content,
                video_url: lesson.video,
                video_provider: lesson.video.map(|_| "youtube"),
                duration_minutes: lesson.minutes,
                preview: lesson.preview,
                position: position as i32,
            })
            .await?;

            if section_position == 0 && position == 0 {
                create!(LessonResource {
                    lesson_id: lesson_row.id,
                    title: "Course workbook (PDF)",
                    file_url: "https://www.w3.org/WAI/ER/tests/xhtml/testfiles/resources/pdf/dummy.pdf",
                    file_type: "application/pdf",
                    file_size: 13_264_i64,
                })
                .await?;
            }
        }
    }

    Ok(course)
}

fn slugify(value: &str) -> String {
    let slug: String = value
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();

    slug.split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

const COURSES: &[SeedCourse] = &[
    SeedCourse {
        title: "Foundations of Learning Design",
        slug: "learning-design-foundations",
        subtitle: "Plan, build and evaluate courses that people actually finish.",
        description: "A practical introduction to instructional design. You will write outcomes, sequence content, choose assessments that measure the right things and review a course with real learner data.",
        category: "Teaching & Learning",
        level: "Beginner",
        price_cents: 0,
        enrollment_key: None,
        sections: &[
            SeedSection {
                title: "Getting oriented",
                summary: "What good learning design looks like and how this course works.",
                lessons: &[
                    SeedLesson {
                        title: "Welcome to the course",
                        minutes: 6,
                        preview: true,
                        video: Some("https://www.youtube.com/watch?v=ysz5S6PUM-U"),
                        content: "## Welcome\n\nThis course gives you a **repeatable process** for designing learning.\n\nBy the end you will be able to:\n\n- write measurable learning outcomes\n- sequence content from simple to complex\n- pick assessments that match your outcomes\n\n> Good design is invisible: learners just notice that things make sense.\n",
                    },
                    SeedLesson {
                        title: "How adults learn",
                        minutes: 12,
                        preview: false,
                        video: None,
                        content: "## Principles of adult learning\n\nAdults learn best when content is **relevant**, **problem-centred** and respects what they already know.\n\n| Principle | What it means for you |\n| --- | --- |\n| Relevance | Tie every lesson to a job task |\n| Autonomy | Let learners choose their path |\n| Experience | Build on prior knowledge |\n\nRead more in the [Wikipedia article on andragogy](https://en.wikipedia.org/wiki/Andragogy).\n",
                    },
                ],
            },
            SeedSection {
                title: "Designing the course",
                summary: "From outcomes to a finished outline.",
                lessons: &[
                    SeedLesson {
                        title: "Writing learning outcomes",
                        minutes: 15,
                        preview: false,
                        video: None,
                        content: "## Outcomes first\n\nA good outcome has a *verb*, a *condition* and a *standard*.\n\n1. Choose an observable verb (\"explain\", \"build\", \"compare\").\n2. Describe the conditions.\n3. Define what success looks like.\n\n```text\nGiven a customer complaint, the learner will draft a reply that follows the tone guide.\n```\n",
                    },
                    SeedLesson {
                        title: "Sequencing and pacing",
                        minutes: 10,
                        preview: false,
                        video: None,
                        content: "## Sequencing\n\nMove from **concrete to abstract** and from **guided to independent** practice.\n\n- [x] Start with a worked example\n- [ ] Fade the scaffolding\n- [ ] Finish with an open task\n",
                    },
                ],
            },
        ],
    },
    SeedCourse {
        title: "Writing for the Web",
        slug: "writing-for-the-web",
        subtitle: "Clear, scannable writing for pages, emails and help docs.",
        description: "Learn how people read online and how to write for them: front-loaded sentences, useful headings, plain language and accessible links.",
        category: "Communication",
        level: "Beginner",
        price_cents: 0,
        enrollment_key: None,
        sections: &[SeedSection {
            title: "Plain language",
            summary: "Say it simply.",
            lessons: &[
                SeedLesson {
                    title: "How people read online",
                    minutes: 8,
                    preview: true,
                    video: None,
                    content: "## People scan\n\nMost readers scan in an **F-shaped pattern**. Put the important words first.\n",
                },
                SeedLesson {
                    title: "Headings and links that help",
                    minutes: 9,
                    preview: false,
                    video: None,
                    content: "## Headings\n\nUse headings as signposts. Write link text that describes the destination — never \"click here\".\n",
                },
            ],
        }],
    },
    SeedCourse {
        title: "Data Literacy for Managers",
        slug: "data-literacy-for-managers",
        subtitle: "Read charts, question numbers and make better decisions.",
        description: "A premium course for people leaders. Learn to interpret dashboards, spot misleading charts and ask analysts the right questions.",
        category: "Leadership",
        level: "Intermediate",
        price_cents: 4900,
        enrollment_key: None,
        sections: &[SeedSection {
            title: "Reading data",
            summary: "Charts, averages and uncertainty.",
            lessons: &[
                SeedLesson {
                    title: "Why averages lie",
                    minutes: 11,
                    preview: true,
                    video: None,
                    content: "## Mean, median and mode\n\nA single outlier can drag the **mean** a long way. Ask for the **median** and the spread.\n",
                },
                SeedLesson {
                    title: "Reading a dashboard",
                    minutes: 14,
                    preview: false,
                    video: None,
                    content: "## Dashboards\n\nCheck the axis, the time range and the denominator before you react to a number.\n",
                },
            ],
        }],
    },
    SeedCourse {
        title: "Cohort Facilitation Lab",
        slug: "cohort-facilitation-lab",
        subtitle: "For invited facilitators — ask your programme lead for the enrolment key.",
        description: "A closed cohort for facilitators. Enrol with the key shared by your programme lead (the demo key is `FACILITATE`).",
        category: "Teaching & Learning",
        level: "Advanced",
        price_cents: 0,
        enrollment_key: Some("FACILITATE"),
        sections: &[SeedSection {
            title: "Running live sessions",
            summary: "Energy, pacing and inclusion.",
            lessons: &[SeedLesson {
                title: "Opening a session well",
                minutes: 7,
                preview: false,
                video: None,
                content: "## The first five minutes\n\nState the purpose, the plan and how people can participate.\n",
            }],
        }],
    },
];
