use std::collections::HashMap;

use laravel::db;
use laravel::model::create;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::{badges, learning_plans};
use crate::models::{
    ActivityCompetency, Competency, CompetencyEvidence, CompetencyFramework, CourseCompetency, ProficiencyScale,
    ScaleLevel, User, UserCompetency,
};

/// The organisation's default three-step scale, created on first use.
pub async fn default_scale(organization_id: i64) -> laravel::Result<ProficiencyScale> {
    if let Some(scale) = ProficiencyScale::query()
        .filter(ProficiencyScale::organization_id.eq(organization_id))
        .order_by(ProficiencyScale::id)
        .first()
        .await?
    {
        return Ok(scale);
    }

    create_scale(
        Some(organization_id),
        "Not yet / Competent / Proficient",
        &[
            level(1, "Not yet competent", false),
            level(2, "Competent", true),
            level(3, "Proficient", true),
        ],
        2,
    )
    .await
}

fn level(value: i32, name: &str, proficient: bool) -> ScaleLevel {
    ScaleLevel {
        value,
        name: name.to_owned(),
        proficient,
    }
}

pub async fn create_scale(
    organization_id: Option<i64>,
    name: &str,
    levels: &[ScaleLevel],
    default_rating: i32,
) -> laravel::Result<ProficiencyScale> {
    create!(ProficiencyScale {
        organization_id,
        name,
        levels: serde_json::to_value(levels)?,
        default_rating,
    })
    .await
}

pub async fn scale_for(competency: &Competency) -> laravel::Result<ProficiencyScale> {
    let framework = CompetencyFramework::find_or_fail(competency.framework_id).await?;
    ProficiencyScale::find_or_fail(framework.scale_id).await
}

pub async fn organization_of(competency: &Competency) -> laravel::Result<i64> {
    Ok(CompetencyFramework::find_or_fail(competency.framework_id)
        .await?
        .organization_id)
}

/// Where a rating came from, kept as evidence alongside the rating.
pub struct Evidence<'a> {
    pub kind: &'a str,
    pub course_id: Option<i64>,
    pub assessment_id: Option<i64>,
    pub lesson_id: Option<i64>,
    pub note: Option<&'a str>,
    pub actor: Option<&'a User>,
    pub idempotency_key: Option<String>,
}

impl Evidence<'_> {
    pub fn manual<'a>(actor: &'a User, note: Option<&'a str>) -> Evidence<'a> {
        Evidence {
            kind: "manual_rating",
            course_id: None,
            assessment_id: None,
            lesson_id: None,
            note,
            actor: Some(actor),
            idempotency_key: None,
        }
    }
}

/// Records evidence and sets the learner's rating. Teachers may set any level; automatic rules
/// only ever raise a learner to proficiency and never overwrite a proficient rating.
pub async fn rate(
    user_id: i64,
    competency: &Competency,
    rating: Option<i32>,
    evidence: Evidence<'_>,
) -> laravel::Result<bool> {
    if let Some(key) = &evidence.idempotency_key
        && CompetencyEvidence::query()
            .filter(CompetencyEvidence::idempotency_key.eq(key.as_str()))
            .exists()
            .await?
    {
        return Ok(false);
    }

    let scale = scale_for(competency).await?;
    let manual = evidence.actor.is_some();
    let current = UserCompetency::query()
        .filter(UserCompetency::user_id.eq(user_id) & UserCompetency::competency_id.eq(competency.id))
        .first()
        .await?;

    create!(CompetencyEvidence {
        user_id,
        competency_id: competency.id,
        kind: evidence.kind,
        course_id: evidence.course_id,
        assessment_id: evidence.assessment_id,
        lesson_id: evidence.lesson_id,
        rating,
        note: evidence.note,
        actor_id: evidence.actor.map(|actor| actor.id),
        idempotency_key: evidence.idempotency_key.clone(),
    })
    .await?;

    let Some(rating) = rating else {
        return Ok(false);
    };
    if !manual && current.as_ref().is_some_and(|current| current.proficient) {
        return Ok(false);
    }
    if scale.level(rating).is_none() {
        return Err(laravel::Error::msg("rating is not on the competency's scale"));
    }

    let proficient = scale.is_proficient(rating);
    let (competency_id, rated_by, now) = (
        competency.id,
        evidence.actor.map(|actor| actor.id),
        laravel::now().timestamp(),
    );
    db::query!(
        "INSERT INTO user_competencies (user_id, competency_id, rating, proficient, rated_by_id, rated_at, created_at, updated_at)
         VALUES ({user_id}, {competency_id}, {rating}, {proficient}, {rated_by}, {now}, {now}, {now})
         ON CONFLICT (user_id, competency_id) DO UPDATE
           SET rating = {rating}, proficient = {proficient}, rated_by_id = {rated_by}, rated_at = {now}, updated_at = {now}"
    )
    .update()
    .await?;

    if proficient {
        Box::pin(complete_parent(user_id, competency)).await?;
    }
    let organization_id = organization_of(competency).await?;
    learning_plans::refresh_for_user(user_id).await?;
    badges::evaluate_user(user_id, Some(organization_id)).await?;

    Ok(true)
}

/// Moodle's "complete when all children are complete" rule.
async fn complete_parent(user_id: i64, competency: &Competency) -> laravel::Result<()> {
    let Some(parent_id) = competency.parent_id else {
        return Ok(());
    };
    let Some(parent) = Competency::find(parent_id).await? else {
        return Ok(());
    };
    if !parent.complete_when_children_proficient {
        return Ok(());
    }

    let children: Vec<i64> = Competency::query()
        .filter(Competency::parent_id.eq(parent.id))
        .pluck(Competency::id)
        .await?;
    let proficient = UserCompetency::query()
        .filter(UserCompetency::user_id.eq(user_id) & UserCompetency::competency_id.is_in(children.clone()))
        .filter(UserCompetency::proficient.eq(true))
        .count()
        .await?;
    if proficient < children.len() as u64 {
        return Ok(());
    }

    let scale = scale_for(&parent).await?;
    rate(
        user_id,
        &parent,
        Some(scale.default_rating),
        Evidence {
            kind: "child_competencies",
            course_id: None,
            assessment_id: None,
            lesson_id: None,
            note: Some("Every child competency is proficient."),
            actor: None,
            idempotency_key: Some(format!("children:{user_id}:{}", parent.id)),
        },
    )
    .await?;

    Ok(())
}

/// Applies course competency rules once a learner completes the course.
pub async fn course_completed(user_id: i64, course_id: i64) -> laravel::Result<()> {
    let links = CourseCompetency::query()
        .filter(CourseCompetency::course_id.eq(course_id))
        .get()
        .await?;

    for link in links {
        let Some(competency) = Competency::find(link.competency_id).await? else {
            continue;
        };
        let rating = outcome_rating(&link.rule_outcome, &competency).await?;
        rate(
            user_id,
            &competency,
            rating,
            Evidence {
                kind: "course_completed",
                course_id: Some(course_id),
                assessment_id: None,
                lesson_id: None,
                note: None,
                actor: None,
                idempotency_key: Some(format!("course:{user_id}:{course_id}:{}", competency.id)),
            },
        )
        .await?;
    }

    Ok(())
}

/// Applies activity rules when a learner passes a linked assessment at or above its minimum grade.
pub async fn assessment_passed(user_id: i64, assessment_id: i64, course_id: i64, score: i32) -> laravel::Result<()> {
    let links = ActivityCompetency::query()
        .filter(ActivityCompetency::assessment_id.eq(assessment_id))
        .get()
        .await?;

    for link in links
        .into_iter()
        .filter(|link| link.min_score.is_none_or(|min| score >= min))
    {
        let Some(competency) = Competency::find(link.competency_id).await? else {
            continue;
        };
        let rating = outcome_rating(&link.rule_outcome, &competency).await?;
        rate(
            user_id,
            &competency,
            rating,
            Evidence {
                kind: "assessment_passed",
                course_id: Some(course_id),
                assessment_id: Some(assessment_id),
                lesson_id: None,
                note: None,
                actor: None,
                idempotency_key: Some(format!("assessment:{user_id}:{assessment_id}:{}", competency.id)),
            },
        )
        .await?;
    }

    Ok(())
}

pub async fn lesson_completed(user_id: i64, lesson_id: i64, course_id: i64) -> laravel::Result<()> {
    let links = ActivityCompetency::query()
        .filter(ActivityCompetency::lesson_id.eq(lesson_id))
        .get()
        .await?;

    for link in links {
        let Some(competency) = Competency::find(link.competency_id).await? else {
            continue;
        };
        let rating = outcome_rating(&link.rule_outcome, &competency).await?;
        rate(
            user_id,
            &competency,
            rating,
            Evidence {
                kind: "lesson_completed",
                course_id: Some(course_id),
                assessment_id: None,
                lesson_id: Some(lesson_id),
                note: None,
                actor: None,
                idempotency_key: Some(format!("lesson:{user_id}:{lesson_id}:{}", competency.id)),
            },
        )
        .await?;
    }

    Ok(())
}

async fn outcome_rating(outcome: &str, competency: &Competency) -> laravel::Result<Option<i32>> {
    Ok(match outcome {
        "complete" => Some(scale_for(competency).await?.default_rating),
        _ => None,
    })
}

pub const OUTCOMES: &[(&str, &str)] = &[("complete", "Mark proficient"), ("evidence", "Attach evidence only")];

pub fn is_outcome(value: &str) -> bool {
    OUTCOMES.iter().any(|(key, _)| *key == value)
}

/// A framework's competencies in tree order, each with its depth.
#[derive(Serialize, Clone)]
pub struct TreeNode {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub short_name: String,
    pub id_number: String,
    pub description: Option<String>,
    pub complete_when_children_proficient: bool,
    pub depth: usize,
}

pub async fn tree(framework_id: i64) -> laravel::Result<Vec<TreeNode>> {
    let competencies = Competency::query()
        .filter(Competency::framework_id.eq(framework_id))
        .order_by(Competency::position)
        .order_by(Competency::id)
        .get()
        .await?;

    let mut children: HashMap<Option<i64>, Vec<&Competency>> = HashMap::new();
    for competency in &competencies {
        children.entry(competency.parent_id).or_default().push(competency);
    }

    let mut nodes = Vec::with_capacity(competencies.len());
    let mut stack: Vec<(&Competency, usize)> = children
        .get(&None)
        .map(|roots| roots.iter().rev().map(|root| (*root, 0)).collect())
        .unwrap_or_default();
    while let Some((competency, depth)) = stack.pop() {
        nodes.push(TreeNode {
            id: competency.id,
            parent_id: competency.parent_id,
            short_name: competency.short_name.clone(),
            id_number: competency.id_number.clone(),
            description: competency.description.clone(),
            complete_when_children_proficient: competency.complete_when_children_proficient,
            depth,
        });
        if let Some(kids) = children.get(&Some(competency.id)) {
            stack.extend(kids.iter().rev().map(|kid| (*kid, depth + 1)));
        }
    }

    Ok(nodes)
}

pub const CSV_HEADERS: &[&str] = &[
    "Parent ID number",
    "ID number",
    "Short name",
    "Description",
    "Description format",
    "Scale values",
    "Scale configuration",
    "Rule type (optional)",
    "Rule outcome (optional)",
    "Rule config (optional)",
    "Cross-referenced competency ID numbers",
    "Exported ID (optional)",
    "Is framework",
    "Taxonomy",
];

const RULE_ALL: &str = "core_competency\\competency_rule_all";

/// Exports a framework in the column layout of Moodle's `tool_lpimportcsv`.
pub async fn export_csv(framework: &CompetencyFramework) -> laravel::Result<String> {
    let scale = ProficiencyScale::find_or_fail(framework.scale_id).await?;
    let levels = scale.scale_levels();
    let scale_values = levels
        .iter()
        .map(|level| level.name.clone())
        .collect::<Vec<_>>()
        .join(",");
    let mut configuration = vec![json!({ "scaleid": scale.id.to_string() })];
    configuration.extend(levels.iter().enumerate().map(|(index, level)| {
        json!({
            "id": index + 1,
            "scaledefault": i32::from(level.value == scale.default_rating),
            "proficient": i32::from(level.proficient),
        })
    }));

    let mut rows = vec![vec![
        String::new(),
        framework.id_number.clone(),
        framework.name.clone(),
        framework.description.clone().unwrap_or_default(),
        "1".into(),
        scale_values,
        Value::Array(configuration).to_string(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        framework.id.to_string(),
        "1".into(),
        "competency".into(),
    ]];

    let nodes = tree(framework.id).await?;
    let id_numbers: HashMap<i64, String> = nodes.iter().map(|node| (node.id, node.id_number.clone())).collect();
    for node in nodes {
        rows.push(vec![
            node.parent_id
                .and_then(|id| id_numbers.get(&id).cloned())
                .unwrap_or_default(),
            node.id_number,
            node.short_name,
            node.description.unwrap_or_default(),
            "1".into(),
            String::new(),
            String::new(),
            if node.complete_when_children_proficient {
                RULE_ALL.into()
            } else {
                String::new()
            },
            if node.complete_when_children_proficient {
                "3".into()
            } else {
                "0".into()
            },
            String::new(),
            String::new(),
            node.id.to_string(),
            String::new(),
            String::new(),
        ]);
    }

    Ok(crate::actions::analytics::csv(CSV_HEADERS, &rows))
}

#[derive(Debug, PartialEq)]
pub struct ImportedCompetency {
    pub parent_id_number: Option<String>,
    pub id_number: String,
    pub short_name: String,
    pub description: Option<String>,
    pub complete_when_children_proficient: bool,
}

#[derive(Debug, PartialEq)]
pub struct ImportedFramework {
    pub id_number: String,
    pub name: String,
    pub description: Option<String>,
    pub levels: Vec<ScaleLevel>,
    pub default_rating: i32,
    pub competencies: Vec<ImportedCompetency>,
}

/// Parses a Moodle competency framework CSV. Returns a readable reason when the file is unusable.
pub fn parse_csv(text: &str) -> Result<ImportedFramework, String> {
    let rows = csv_rows(text.trim_start_matches('\u{feff}'));
    let Some((header, body)) = rows.split_first() else {
        return Err("The file is empty.".into());
    };
    let column = |name: &str| header.iter().position(|cell| cell.trim().eq_ignore_ascii_case(name));
    let (Some(id_col), Some(name_col)) = (column("ID number"), column("Short name")) else {
        return Err("The file needs \"ID number\" and \"Short name\" columns.".into());
    };
    let parent_col = column("Parent ID number");
    let description_col = column("Description");
    let framework_col = column("Is framework");
    let values_col = column("Scale values");
    let config_col = column("Scale configuration");
    let rule_col = column("Rule type (optional)");
    let cell = |row: &Vec<String>, index: Option<usize>| -> String {
        index
            .and_then(|index| row.get(index))
            .map(|value| value.trim().to_owned())
            .unwrap_or_default()
    };

    let mut framework: Option<ImportedFramework> = None;
    let mut competencies = Vec::new();
    for row in body
        .iter()
        .filter(|row| row.iter().any(|value| !value.trim().is_empty()))
    {
        let id_number = cell(row, Some(id_col));
        let short_name = cell(row, Some(name_col));
        if id_number.is_empty() || short_name.is_empty() {
            return Err("Every row needs an ID number and a short name.".into());
        }
        if id_number.len() > 100 || short_name.len() > 255 {
            return Err(format!("\"{id_number}\" has an ID number or name that is too long."));
        }
        let description = Some(strip_tags(&cell(row, description_col))).filter(|value| !value.is_empty());

        if cell(row, framework_col) == "1" {
            if framework.is_some() {
                return Err("Import one framework per file.".into());
            }
            let (levels, default_rating) = parse_scale(&cell(row, values_col), &cell(row, config_col))?;
            framework = Some(ImportedFramework {
                id_number,
                name: short_name,
                description,
                levels,
                default_rating,
                competencies: Vec::new(),
            });
        } else {
            competencies.push(ImportedCompetency {
                parent_id_number: Some(cell(row, parent_col)).filter(|value| !value.is_empty()),
                id_number,
                short_name,
                description,
                complete_when_children_proficient: cell(row, rule_col).ends_with("competency_rule_all"),
            });
        }
    }

    let mut framework = framework.ok_or("The file has no framework row (\"Is framework\" = 1).")?;
    if competencies.len() > 2000 {
        return Err("A framework can have at most 2,000 competencies.".into());
    }
    let mut seen = std::collections::HashSet::new();
    for competency in &competencies {
        if !seen.insert(competency.id_number.as_str()) {
            return Err(format!("The ID number \"{}\" appears twice.", competency.id_number));
        }
    }
    for competency in &competencies {
        if let Some(parent) = &competency.parent_id_number
            && !seen.contains(parent.as_str())
        {
            return Err(format!(
                "\"{}\" names a parent \"{parent}\" that isn't in the file.",
                competency.id_number
            ));
        }
    }
    framework.competencies = competencies;

    Ok(framework)
}

fn parse_scale(values: &str, configuration: &str) -> Result<(Vec<ScaleLevel>, i32), String> {
    let names: Vec<&str> = values
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    if names.len() < 2 {
        return Ok((
            vec![
                level(1, "Not yet competent", false),
                level(2, "Competent", true),
                level(3, "Proficient", true),
            ],
            2,
        ));
    }

    let config: Vec<Value> = serde_json::from_str(configuration).unwrap_or_default();
    let setting = |index: usize, key: &str| {
        config
            .iter()
            .find(|entry| entry.get("id").and_then(Value::as_i64) == Some(index as i64 + 1))
            .and_then(|entry| entry.get(key))
            .and_then(|value| {
                value
                    .as_i64()
                    .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
            })
            .unwrap_or(0)
            == 1
    };
    let levels: Vec<ScaleLevel> = names
        .iter()
        .enumerate()
        .map(|(index, name)| level(index as i32 + 1, name, setting(index, "proficient")))
        .collect();
    if !levels.iter().any(|level| level.proficient) {
        return Err("The scale configuration must mark at least one value as proficient.".into());
    }
    let default_rating = (0..names.len())
        .find(|index| setting(*index, "scaledefault"))
        .map(|index| index as i32 + 1)
        .or_else(|| levels.iter().find(|level| level.proficient).map(|level| level.value))
        .unwrap_or(1);

    Ok((levels, default_rating))
}

/// Creates the framework, its scale, and its competency tree.
pub async fn import(organization_id: i64, imported: ImportedFramework) -> laravel::Result<CompetencyFramework> {
    db::transaction(async |_| {
        let scale = create_scale(
            Some(organization_id),
            &format!("{} scale", imported.name),
            &imported.levels,
            imported.default_rating,
        )
        .await?;
        let framework = create!(CompetencyFramework {
            organization_id,
            scale_id: scale.id,
            name: &imported.name,
            id_number: &imported.id_number,
            description: imported.description.as_deref(),
        })
        .await?;

        let mut ids: HashMap<&str, i64> = HashMap::new();
        let mut pending: Vec<&ImportedCompetency> = imported.competencies.iter().collect();
        let mut position = 0;
        while !pending.is_empty() {
            let before = pending.len();
            let mut next = Vec::new();
            for item in pending {
                let parent_id = match &item.parent_id_number {
                    Some(parent) => match ids.get(parent.as_str()) {
                        Some(id) => Some(*id),
                        None => {
                            next.push(item);
                            continue;
                        }
                    },
                    None => None,
                };
                let competency = create!(Competency {
                    framework_id: framework.id,
                    parent_id,
                    short_name: &item.short_name,
                    id_number: &item.id_number,
                    description: item.description.as_deref(),
                    complete_when_children_proficient: item.complete_when_children_proficient,
                    position,
                })
                .await?;
                position += 1;
                ids.insert(item.id_number.as_str(), competency.id);
            }
            if next.len() == before {
                return Err(laravel::Error::msg("the competency hierarchy has a cycle"));
            }
            pending = next;
        }

        Ok(framework)
    })
    .await
}

fn strip_tags(value: &str) -> String {
    ammonia::Builder::empty().clean(value).to_string().trim().to_owned()
}

fn csv_rows(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            (true, '"') => quoted = false,
            (true, c) => field.push(c),
            (false, '"') if field.is_empty() => quoted = true,
            (false, ',') => row.push(std::mem::take(&mut field)),
            (false, '\r') => {}
            (false, '\n') => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            (false, c) => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }

    rows.into_iter()
        .map(|row| row.into_iter().map(|cell| unguard(&cell)).collect())
        .collect()
}

/// Undoes the formula-injection guard our exports add to cells starting with `=`, `+`, `-` or `@`...
fn unguard(cell: &str) -> String {
    match cell.strip_prefix('\'') {
        Some(rest) if rest.starts_with(['=', '+', '-', '@']) => rest.to_owned(),
        _ => cell.to_owned(),
    }
}

/// A learner × competency grid for one course, for the competency breakdown report.
#[derive(Serialize)]
pub struct Breakdown {
    pub competencies: Vec<BreakdownCompetency>,
    pub learners: Vec<BreakdownLearner>,
}

#[derive(Serialize)]
pub struct BreakdownCompetency {
    pub id: i64,
    pub short_name: String,
    pub id_number: String,
    pub framework: String,
    pub rule_outcome: String,
    pub proficient: usize,
    pub levels: Vec<ScaleLevel>,
}

#[derive(Serialize)]
pub struct BreakdownLearner {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub ratings: HashMap<i64, BreakdownCell>,
}

#[derive(Serialize)]
pub struct BreakdownCell {
    pub rating: Option<i32>,
    pub label: Option<String>,
    pub proficient: bool,
}

#[derive(db::FromRow)]
struct LinkedCompetency {
    id: i64,
    short_name: String,
    id_number: String,
    framework: String,
    scale_id: i64,
    rule_outcome: String,
}

#[derive(db::FromRow)]
struct LearnerRow {
    id: i64,
    name: String,
    email: String,
}

pub async fn breakdown(course_id: i64) -> laravel::Result<Breakdown> {
    let linked = db::query!(
        "SELECT c.id, c.short_name, c.id_number, f.name AS framework, f.scale_id, cc.rule_outcome
         FROM course_competencies cc
         JOIN competencies c ON c.id = cc.competency_id
         JOIN competency_frameworks f ON f.id = c.framework_id
         WHERE cc.course_id = {course_id}
         ORDER BY f.name, c.position, c.id"
    )
    .select_as::<LinkedCompetency>()
    .await?;
    let learners = db::query!(
        "SELECT u.id, u.name, u.email FROM enrollments e JOIN users u ON u.id = e.user_id
         WHERE e.course_id = {course_id} AND e.status IN ('active', 'completed') AND e.role = 'student'
         ORDER BY u.name, u.id"
    )
    .select_as::<LearnerRow>()
    .await?;

    let competency_ids: Vec<i64> = linked.iter().map(|competency| competency.id).collect();
    let learner_ids: Vec<i64> = learners.iter().map(|learner| learner.id).collect();
    let ratings = UserCompetency::query()
        .filter(UserCompetency::competency_id.is_in(competency_ids) & UserCompetency::user_id.is_in(learner_ids))
        .get()
        .await?;
    let mut scales: HashMap<i64, ProficiencyScale> = HashMap::new();
    for competency in &linked {
        if let std::collections::hash_map::Entry::Vacant(entry) = scales.entry(competency.scale_id) {
            entry.insert(ProficiencyScale::find_or_fail(competency.scale_id).await?);
        }
    }
    let scale_of: HashMap<i64, i64> = linked
        .iter()
        .map(|competency| (competency.id, competency.scale_id))
        .collect();

    let learners: Vec<BreakdownLearner> = learners
        .into_iter()
        .map(|learner| {
            let ratings = ratings
                .iter()
                .filter(|rating| rating.user_id == learner.id)
                .map(|rating| {
                    let label = rating.rating.and_then(|value| {
                        scales
                            .get(&scale_of[&rating.competency_id])
                            .and_then(|scale| scale.level(value))
                            .map(|level| level.name)
                    });
                    (
                        rating.competency_id,
                        BreakdownCell {
                            rating: rating.rating,
                            label,
                            proficient: rating.proficient,
                        },
                    )
                })
                .collect();
            BreakdownLearner {
                id: learner.id,
                name: learner.name,
                email: learner.email,
                ratings,
            }
        })
        .collect();

    let competencies = linked
        .into_iter()
        .map(|competency| BreakdownCompetency {
            proficient: learners
                .iter()
                .filter(|learner| learner.ratings.get(&competency.id).is_some_and(|cell| cell.proficient))
                .count(),
            levels: scales[&competency.scale_id].scale_levels(),
            id: competency.id,
            short_name: competency.short_name,
            id_number: competency.id_number,
            framework: competency.framework,
            rule_outcome: competency.rule_outcome,
        })
        .collect();

    Ok(Breakdown { competencies, learners })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moodle_csv_rows_parse_into_a_framework_tree() {
        let csv = "\"Parent ID number\",\"ID number\",\"Short name\",\"Description\",\"Description format\",\"Scale values\",\"Scale configuration\",\"Rule type (optional)\",\"Rule outcome (optional)\",\"Rule config (optional)\",\"Cross-referenced competency ID numbers\",\"Exported ID (optional)\",\"Is framework\",\"Taxonomy\"\n\
            ,DIG,\"Digital skills\",\"<p>Core</p>\",1,\"Not yet,Competent\",\"[{\"\"scaleid\"\":\"\"2\"\"},{\"\"id\"\":1,\"\"scaledefault\"\":0,\"\"proficient\"\":0},{\"\"id\"\":2,\"\"scaledefault\"\":1,\"\"proficient\"\":1}]\",,,,,1,1,competency\n\
            ,DIG-1,\"Using data\",,1,,,core_competency\\competency_rule_all,3,,,2,,\n\
            DIG-1,DIG-1.1,\"Reading charts\",,1,,,,,,,3,,\n";
        let framework = parse_csv(csv).unwrap();

        assert_eq!(framework.id_number, "DIG");
        assert_eq!(framework.description.as_deref(), Some("Core"));
        assert_eq!(framework.default_rating, 2);
        assert_eq!(
            framework.levels,
            vec![level(1, "Not yet", false), level(2, "Competent", true)]
        );
        assert_eq!(framework.competencies.len(), 2);
        assert!(framework.competencies[0].complete_when_children_proficient);
        assert_eq!(framework.competencies[1].parent_id_number.as_deref(), Some("DIG-1"));
    }

    #[test]
    fn unknown_parents_and_missing_framework_rows_are_rejected() {
        let header = CSV_HEADERS.join(",");
        assert!(
            parse_csv(&format!("{header}\n,A,Alpha,,,,,,,,,,0,\n"))
                .unwrap_err()
                .contains("framework row")
        );
        assert!(
            parse_csv(&format!("{header}\n,F,Frame,,,,,,,,,,1,\nX,A,Alpha,,,,,,,,,,,\n"))
                .unwrap_err()
                .contains("parent")
        );
    }
}
