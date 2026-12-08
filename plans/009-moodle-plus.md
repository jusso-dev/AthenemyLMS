# 009 — Moodle-plus batches

Goal: match Moodle's core feature set (docs.moodle.org/405/en/Features) and do it better — calmer UX,
safe defaults, everything tested end to end. All parity + gap work is merged on `laravel-rust`.

Conventions: `plans/007-slice-conventions.md` and `plans/008-gap-filling.md` still apply, plus:

- Migrations: `2026_12_09_<NN>XXXX_<name>.rs` with your batch number NN.
- Authorization: org capabilities via `OrganizationMembership::has_capability` /
  `CoursePolicy::manage`; add new capability keys to the capability list in `src/models/organization.rs`
  (append only) and to sensible base-role defaults.
- Events: record new lifecycle events through `actions::events::record` and add them to the automation
  trigger list in `src/support/developer/mod.rs` (append only) so automations/webhooks can use them.
- Public API: if your feature has obvious read endpoints, add them under `/api/v1` with a scope, update the
  OpenAPI spec and run `npm run sdk:generate` (keep `npm run sdk:check` green).
- Course outline: batch M1 owns the unified activity outline. Other batches expose their activity
  types by implementing the `Activity` registration M1 defines; until M1 lands, give your activity a
  `section_id` + `position` and link it from the course home via a small additive change.
- Keep `npm run check`, clippy `-D warnings`, full `cargo test` and the Playwright suite green.
- Disk is finite: don't leave dev servers/containers running; per-worktree DBs only.

| NN | Batch | DB | Port |
| --- | --- | --- | --- |
| 31 | M1 Course structure engine (activities, restrict access, completion rules, groups) | athenemy_m1 | 8031 |
| 32 | M2 Badges, competencies, learning plans | athenemy_m2 | 8032 |
| 33 | M3 Collaborative activities (Workshop, Glossary, Wiki, Choice, Feedback, Database, H5P) | athenemy_m3 | 8033 |
| 34 | M4 Assignment marking workflow, annotation, scales/outcomes, overrides | athenemy_m4 | 8034 |
| 35 | M5 Messaging, LTI 1.3, bulk CSV, backup/restore, i18n, site reports, timeline, a11y | athenemy_m5 | 8035 |

After each batch merges: full verification, homelab redeploy (`deploy/homelab/deploy.sh --seed` after a
demo-data reset), `npm run test:e2e:homelab`.
