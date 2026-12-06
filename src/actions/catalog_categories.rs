use serde::Serialize;

use crate::models::CourseCategory;

/// Deepest nesting allowed, counting the root as depth 0.
pub const MAX_DEPTH: usize = 3;

/// A category placed in its tree, in display order (parents before children, siblings by
/// position then name).
#[derive(Debug, Clone, Serialize)]
pub struct CategoryNode {
    pub id: i64,
    pub organization_id: Option<i64>,
    pub parent_id: Option<i64>,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub position: i32,
    pub depth: usize,
    pub path: String,
}

/// Flattens categories into display order with their depth and `Parent › Child` path. Categories
/// whose parent is missing from `categories` are treated as roots.
pub fn tree(mut categories: Vec<CourseCategory>) -> Vec<CategoryNode> {
    categories.sort_by_key(|category| (category.position, category.name.to_lowercase(), category.id));
    let ids: Vec<i64> = categories.iter().map(|category| category.id).collect();
    let mut nodes = Vec::with_capacity(categories.len());
    let mut visited = Vec::new();

    let roots = categories
        .iter()
        .filter(|category| category.parent_id.is_none_or(|parent| !ids.contains(&parent)));
    for root in roots {
        push_subtree(root, &categories, 0, "", &mut nodes, &mut visited);
    }

    nodes
}

fn push_subtree(
    category: &CourseCategory,
    all: &[CourseCategory],
    depth: usize,
    prefix: &str,
    nodes: &mut Vec<CategoryNode>,
    visited: &mut Vec<i64>,
) {
    if visited.contains(&category.id) {
        return;
    }
    visited.push(category.id);

    let path = if prefix.is_empty() {
        category.name.clone()
    } else {
        format!("{prefix} › {}", category.name)
    };
    nodes.push(CategoryNode {
        id: category.id,
        organization_id: category.organization_id,
        parent_id: category.parent_id,
        name: category.name.clone(),
        slug: category.slug.clone(),
        description: category.description.clone(),
        position: category.position,
        depth,
        path: path.clone(),
    });

    for child in all.iter().filter(|child| child.parent_id == Some(category.id)) {
        push_subtree(child, all, depth + 1, &path, nodes, visited);
    }
}

/// The ids of `root` and every category beneath it.
pub fn descendant_ids(root: i64, categories: &[CourseCategory]) -> Vec<i64> {
    let mut ids = vec![root];
    let mut index = 0;

    while index < ids.len() {
        let parent = ids[index];
        for category in categories.iter().filter(|category| category.parent_id == Some(parent)) {
            if !ids.contains(&category.id) {
                ids.push(category.id);
            }
        }
        index += 1;
    }

    ids
}

/// The depth `category_id` sits at (root = 0), following parents within `categories`.
pub fn depth_of(category_id: i64, categories: &[CourseCategory]) -> usize {
    let mut depth = 0;
    let mut current = categories.iter().find(|category| category.id == category_id);

    while let Some(parent_id) = current.and_then(|category| category.parent_id) {
        depth += 1;
        if depth > MAX_DEPTH + 1 {
            break;
        }
        current = categories.iter().find(|category| category.id == parent_id);
    }

    depth
}

/// The height of the subtree under `root` (a leaf has height 0).
pub fn height_of(root: i64, categories: &[CourseCategory]) -> usize {
    categories
        .iter()
        .filter(|category| category.parent_id == Some(root))
        .map(|child| 1 + height_of(child.id, categories))
        .max()
        .unwrap_or(0)
}

/// Every category in one scope: global (`None`) or an organisation's.
pub async fn in_scope(organization_id: Option<i64>) -> laravel::Result<Vec<CourseCategory>> {
    CourseCategory::query()
        .filter(match organization_id {
            Some(id) => CourseCategory::organization_id.eq(id),
            None => CourseCategory::organization_id.is_null(),
        })
        .get()
        .await
}
