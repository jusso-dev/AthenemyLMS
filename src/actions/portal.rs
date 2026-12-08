use laravel::db::{self, Condition};
use laravel::model::{create, update};
use serde::Serialize;
use serde_json::{Value, json};

use crate::models::{
    Course, CourseStatus, CourseVisibility, OrganizationMembership, OrganizationPortal, PortalBlock, PortalBlockType,
    PortalPage, PortalPageType, PortalStatus,
};

pub const FONTS: &[&str] = &["sans", "serif", "mono", "rounded"];
pub const BUTTON_STYLES: &[&str] = &["rounded", "pill", "square"];
pub const THEME_MODES: &[&str] = &["system", "light", "dark"];

#[derive(Serialize)]
pub struct PortalTheme {
    pub logo_url: Option<String>,
    pub primary_color: String,
    pub accent_color: String,
    pub font_family: String,
    pub button_style: String,
    pub theme_mode: String,
    pub nav_links: Value,
    pub footer_links: Value,
}

/// Returns the organisation's portal, creating it with starter pages on first use.
pub async fn ensure(organization_id: i64) -> laravel::Result<OrganizationPortal> {
    if let Some(portal) = OrganizationPortal::query()
        .filter(OrganizationPortal::organization_id.eq(organization_id))
        .first()
        .await?
    {
        return Ok(portal);
    }

    let portal = create!(OrganizationPortal {
        organization_id,
        nav_links: default_nav_links(),
        footer_links: json!([{ "label": "Dashboard", "href": "/dashboard" }]),
    })
    .await?;

    let home = create_page(&portal, PortalPageType::Home, "home", "Homepage").await?;
    for (position, kind) in [
        PortalBlockType::Hero,
        PortalBlockType::FeaturedCourses,
        PortalBlockType::RichText,
        PortalBlockType::Faq,
        PortalBlockType::Cta,
    ]
    .into_iter()
    .enumerate()
    {
        add_block(&home, kind, position as i32).await?;
    }

    let catalog = create_page(&portal, PortalPageType::Catalog, "courses", "Course catalogue").await?;
    add_block(&catalog, PortalBlockType::CourseCatalog, 0).await?;

    Ok(portal)
}

pub async fn create_page(
    portal: &OrganizationPortal,
    kind: PortalPageType,
    slug: &str,
    title: &str,
) -> laravel::Result<PortalPage> {
    create!(PortalPage {
        portal_id: portal.id,
        kind,
        slug,
        title,
        seo_title: title,
    })
    .await
}

pub async fn add_block(page: &PortalPage, kind: PortalBlockType, position: i32) -> laravel::Result<PortalBlock> {
    create!(PortalBlock {
        page_id: page.id,
        kind,
        position,
        config: default_config(kind),
    })
    .await
}

pub async fn next_position(page_id: i64) -> laravel::Result<i32> {
    let last = PortalBlock::query()
        .filter(PortalBlock::page_id.eq(page_id))
        .order_by(PortalBlock::position.desc())
        .value(PortalBlock::position)
        .await?;

    Ok(last.map_or(0, |position| position + 1))
}

/// Swaps a block with its neighbour so positions stay dense and ordered.
pub async fn move_block(mut block: PortalBlock, up: bool) -> laravel::Result<()> {
    let blocks = PortalBlock::query()
        .filter(PortalBlock::page_id.eq(block.page_id))
        .order_by(PortalBlock::position)
        .order_by(PortalBlock::id)
        .get()
        .await?;
    let Some(index) = blocks.iter().position(|candidate| candidate.id == block.id) else {
        return Ok(());
    };
    let target = if up { index.checked_sub(1) } else { Some(index + 1) };
    let Some(mut neighbour) = target.and_then(|target| blocks.get(target).cloned()) else {
        return Ok(());
    };

    let (own, other) = (index as i32, target.unwrap_or(index) as i32);
    db::transaction(async |_| {
        update!(block { position: other }).await?;
        update!(neighbour { position: own }).await?;
        Ok(())
    })
    .await?;

    Ok(())
}

/// Copies every draft theme, page and block onto its published fields.
pub async fn publish(mut portal: OrganizationPortal) -> laravel::Result<OrganizationPortal> {
    let now = laravel::now();

    db::transaction(async |_| {
        let theme = serde_json::to_value(draft_theme(&portal))?;
        update!(portal {
            status: PortalStatus::Published,
            published_theme: theme,
            published_at: now.clone(),
        })
        .await?;

        let pages = PortalPage::query()
            .filter(PortalPage::portal_id.eq(portal.id))
            .get()
            .await?;
        for mut page in pages {
            let (title, seo_title, seo_description) =
                (page.title.clone(), page.seo_title.clone(), page.seo_description.clone());
            update!(page {
                status: PortalStatus::Published,
                published_title: title,
                published_seo_title: seo_title,
                published_seo_description: seo_description,
                published_at: now.clone(),
            })
            .await?;
        }

        let page_ids = PortalPage::query()
            .filter(PortalPage::portal_id.eq(portal.id))
            .pluck(PortalPage::id)
            .await?;
        let blocks = PortalBlock::query()
            .filter(PortalBlock::page_id.is_in(page_ids))
            .get()
            .await?;
        for mut block in blocks {
            let config = block.config.clone();
            update!(block {
                published_config: config,
                published_at: now.clone(),
            })
            .await?;
        }

        Ok(())
    })
    .await?;

    Ok(portal)
}

pub async fn unpublish(mut portal: OrganizationPortal) -> laravel::Result<OrganizationPortal> {
    update!(portal {
        status: PortalStatus::Draft
    })
    .await?;

    Ok(portal)
}

pub fn draft_theme(portal: &OrganizationPortal) -> PortalTheme {
    PortalTheme {
        logo_url: portal.logo_url.clone(),
        primary_color: portal.primary_color.clone(),
        accent_color: portal.accent_color.clone(),
        font_family: portal.font_family.clone(),
        button_style: portal.button_style.clone(),
        theme_mode: portal.theme_mode.clone(),
        nav_links: portal.nav_links.clone(),
        footer_links: portal.footer_links.clone(),
    }
}

pub fn published_theme(portal: &OrganizationPortal) -> Value {
    portal
        .published_theme
        .clone()
        .unwrap_or_else(|| serde_json::to_value(draft_theme(portal)).unwrap_or(Value::Null))
}

/// Published courses the portal may list: the organisation's own, visible publicly.
pub async fn courses(portal: &OrganizationPortal, limit: u64) -> laravel::Result<Vec<Course>> {
    Course::query()
        .filter(listed_on(portal).await?)
        .filter(Course::status.eq(CourseStatus::Published))
        .filter(Course::visibility.eq(CourseVisibility::Public))
        .with(Course::instructor)
        .latest(Course::published_at)
        .order_by(Course::id.desc())
        .limit(limit)
        .get()
        .await
}

/// The organisation's own courses, plus (when the portal opts in) public courses its instructors
/// teach outside any organisation...
pub async fn listed_on(portal: &OrganizationPortal) -> laravel::Result<Condition> {
    let own = Course::organization_id.eq(portal.organization_id);
    if !portal.include_instructor_courses {
        return Ok(own);
    }

    let instructor_ids = OrganizationMembership::query()
        .filter(OrganizationMembership::organization_id.eq(portal.organization_id))
        .pluck(OrganizationMembership::user_id)
        .await?;

    Ok(own | (Course::organization_id.is_null() & Course::instructor_id.is_in(instructor_ids)))
}

pub fn parse_links(input: &str) -> Value {
    let links: Vec<Value> = input
        .lines()
        .filter_map(|line| {
            let (label, href) = line.split_once('|')?;
            let (label, href) = (label.trim(), href.trim());
            (!label.is_empty() && is_portal_href(href)).then(|| json!({ "label": label, "href": href }))
        })
        .take(12)
        .collect();

    Value::Array(links)
}

/// Allows site paths, portal-relative slugs (`courses`, `p/about`, empty for home) and http(s) URLs,
/// so a stored link can never carry a `javascript:` or `data:` scheme.
pub fn is_portal_href(href: &str) -> bool {
    let lower = href.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return true;
    }
    if href.starts_with("//") {
        return false;
    }

    href.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '/' | '#' | '?' | '=' | '&' | '.'))
}

fn default_nav_links() -> Value {
    json!([
        { "label": "Home", "href": "" },
        { "label": "Courses", "href": "courses" },
    ])
}

pub fn default_config(kind: PortalBlockType) -> Value {
    match kind {
        PortalBlockType::Hero => json!({
            "eyebrow": "Online learning",
            "heading": "Build practical skills with our courses",
            "body": "Explore guided lessons, track progress, and return to learning whenever you are ready.",
            "cta_label": "Browse courses",
            "cta_href": "courses",
        }),
        PortalBlockType::FeaturedCourses => json!({
            "eyebrow": "Featured",
            "heading": "Start with these courses",
            "body": "Published courses from this organisation appear here.",
            "course_limit": 3,
        }),
        PortalBlockType::CourseCatalog => json!({
            "heading": "Course catalogue",
            "body": "Find the course that fits your next step.",
            "course_limit": 12,
        }),
        PortalBlockType::RichText => json!({
            "heading": "About this school",
            "body": "Share what learners can expect, who the training is for, and how your organisation supports their progress.",
        }),
        PortalBlockType::Image => json!({
            "image_url": "",
            "image_alt": "Learning portal image",
            "caption": "",
        }),
        PortalBlockType::ImageText => json!({
            "eyebrow": "Why learn here",
            "heading": "A focused learning experience",
            "body": "Pair a strong image with a short explanation of your learning approach, outcomes, or community.",
            "image_url": "",
            "image_alt": "Learner experience image",
            "image_side": "right",
        }),
        PortalBlockType::Faq => json!({
            "heading": "Frequently asked questions",
            "items": [
                { "question": "How do I access a course?", "answer": "Sign in and open your learner dashboard." },
                { "question": "Can I get a certificate?", "answer": "Certificates are issued when a course enables them and you meet its completion requirements." },
            ],
        }),
        PortalBlockType::Cta => json!({
            "heading": "Ready to begin?",
            "body": "Create an account or return to your learner dashboard.",
            "cta_label": "Get started",
            "cta_href": "/register",
        }),
        PortalBlockType::Testimonials => json!({
            "heading": "Learner outcomes",
            "items": [
                { "quote": "The course structure made it easy to keep going.", "author": "Recent graduate" },
                { "quote": "I knew exactly what to do next after each lesson.", "author": "Team lead" },
            ],
        }),
        PortalBlockType::LoginSignup => json!({
            "heading": "Join this learning portal",
            "body": "Sign in to continue learning or create an account to enrol.",
        }),
    }
}
