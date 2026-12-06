use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::course_structure::{
    activities, activity_settings, completion_criteria, completion_marks, completion_report, group_imports,
    group_members, groupings, groups, section_restrictions,
};

/// Teacher routes for the course structure engine. Registered on the `web` group in `src/app.rs`.
pub fn routes(route: &mut Router) {
    route
        .prefix("/dashboard/courses/{course}")
        .middleware(Authenticate)
        .group(|route| {
            route.post("/activities", activities::store);
            route.get("/activities/{course_module}/edit", activity_settings::edit);
            route.put("/activities/{course_module}", activity_settings::update);
            route.delete("/activities/{course_module}", activities::destroy);
            route.put("/sections/{course_section}/restrictions", section_restrictions::update);

            route.get("/completion", completion_criteria::edit);
            route.put("/completion", completion_criteria::update);
            route.get("/completion-report", completion_report::index);
            route.post("/completion-marks", completion_marks::store);

            route.get("/groups", groups::index);
            route.post("/groups", groups::store);
            route.put("/group-mode", groups::update_mode);
            route.post("/groups/auto", groups::auto_create);
            route.post("/groups/import", group_imports::store);
            route.put("/groups/{course_group}", groups::update);
            route.delete("/groups/{course_group}", groups::destroy);
            route.post("/groups/{course_group}/members", group_members::store);
            route.delete("/groups/{course_group}/members/{member}", group_members::destroy);
            route.post("/groupings", groupings::store);
            route.put("/groupings/{course_grouping}", groupings::update);
            route.delete("/groupings/{course_grouping}", groupings::destroy);
        });
}
