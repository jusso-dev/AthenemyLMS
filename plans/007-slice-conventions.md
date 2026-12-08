# 007 — Slice conventions for the Laravel Rust port

Every feature slice is built in its own git worktree and merged back to `laravel-rust`.
Read this file, `AGENTS.md`, and the relevant `.agents/skills/*/SKILL.md` before coding.
Framework docs (exact version): `bash .agents/skills/writing-laravel-rust-apps/scripts/docs-path.sh`.
The previous Next.js implementation (behaviour reference only) is at
`/Volumes/MacMini/code-projects/AthenemyLMS-next-ref` (`src/app`, `src/lib`, `tests`).

## File ownership (avoid merge conflicts)

A slice named `X` owns, and should only create or edit:

- `src/routes/X.rs` (already registered on the `web` group in `src/app.rs`)
- `src/http/handlers/X/**`
- `src/actions/X.rs` or `src/actions/X/**` (add `pub mod X;` to `src/actions/mod.rs` — one line, append only)
- `src/jobs/X.rs`, `src/mail/X.rs`, `src/support/X.rs` if needed (append one `pub mod` line to the parent `mod.rs`, creating it if missing; register new top-level modules in `src/lib.rs` with one appended line)
- `resources/js/pages/X/**` and `resources/js/components/X/**`
- `tests/X.rs` (and `tests/X_*.rs`)
- New migrations only as `database/migrations/2026_12_07_<slice-number>NN_<name>.rs` (slice numbers below) and only for new tables/columns the slice needs.

Shared files — **append-only, minimal edits**: `src/models/*.rs` (add methods/factories/policies to existing models; new models go in a new file `src/models/X_extra.rs` plus one `mod`/`pub use` line in `src/models/mod.rs`), `database/seeders/mod.rs` (add a call to `crate::seeders::X::seed()` style function in a new file `database/seeders/X.rs`), `Cargo.toml` (new deps only), `package.json` (new deps only).

Do not edit: `src/app.rs` (except API/webhook route registration for developer/commerce/scorm slices, noted in their brief), layouts, `resources/js/components/ui/**`, `src/http/middleware/**`, existing migrations.

| Slice | # | Slice | # |
| --- | --- | --- | --- |
| catalog | 01 | developer | 08 |
| learning | 02 | automations | 09 |
| authoring | 03 | analytics | 10 |
| assessments | 04 | scorm | 11 |
| organizations | 05 | social | 12 |
| portal | 06 | admin | 13 |
| commerce | 07 | | |

## URL map (dashboard nav already links these)

- Public: `/courses`, `/courses/{slug}`, `/about`, `/pricing`, `/certificates/verify`, `/certificates/{number}`, `/s/{org}/...`, `/invitations/{token}`
- Learner: `/learn/{course_slug}` (course home), `/learn/{course_slug}/lessons/{lesson}`, `/dashboard/my-courses`, `/dashboard/grades`, `/dashboard/calendar`, `/dashboard/notifications`
- Teacher: `/dashboard/courses`, `/dashboard/courses/create`, `/dashboard/courses/{course}/...`, `/dashboard/library`, `/dashboard/analytics`
- Org admin: `/dashboard/organization`, `/dashboard/site`, `/dashboard/automations`, `/dashboard/commerce`, `/dashboard/developer`
- Account: `/dashboard/admin`, `/dashboard/billing`, `/dashboard/settings`

## Backend conventions

- Use `Authenticated(user): Authenticated<User>` and wrap authenticated routes in `route.middleware(Authenticate).group(..)`.
- Authorize explicitly. Course management: `CoursePolicy::manage` (`user.authorize(CoursePolicy::manage, &course).await?`) — admins, the instructor, or org owner/admin/instructor. Prefer 404 for cross-tenant access.
- Learner access: `Enrollment::has_access(user.id, course.id)`. Enrol with `actions::enrollments::enroll`.
- Emit domain events with `actions::events::record(NewEvent{..})` (types: `enrollment.created`, `lesson.completed`, `course.completed`, `assessment.submitted`, `assessment.graded`, `certificate.issued`, `payment.succeeded`, `payment.refunded`, `member.joined`). Audit admin actions with `actions::audit::log`.
- Forms: `#[laravel::input(fills = Model)]` + `Valid<T>` as the last argument. Redirect after writes, flash with `.with("status", "...")` or `inertia::flash("toast", ..)`.
- Enum columns are snake_case strings. JSON array columns are `serde_json::Value`.
- Use `laravel::now()` for time. `Timestamp` arithmetic: `(laravel::now() + 7.days()).timestamp()`.
- Raw SQL only through `db::query!` with `{var}` binds.

## Frontend conventions

- Pages: `resources/js/pages/<Slice>/<Page>.tsx`, rendered with `inertia::render("<Slice>/<Page>", props!{..})`.
- Layouts: `@/layouts/app-layout` (dashboard, `title` prop), `@/layouts/public-layout`, `@/layouts/auth-layout`.
- UI primitives: `@/components/ui/button` (`Button`, `LinkButton`), `card`, `badge`, `form` (`Input`, `Textarea`, `Select`, `Field`, `Checkbox`, `InputError`), `misc` (`PageHeader`, `EmptyState`, `Progress`, `Stat`, `Table`, `Th`, `Td`). Helpers in `@/lib/utils` (`cn`, `formatMoney`, `formatDate`, `formatDateTime`, `percent`). Icons from `lucide-react`.
- Use Inertia `<Form action method>` or `useForm`; `<Link>` for navigation. Type every page's props.
- Brand: navy `#071A3D` / gold `#D4AF37` tokens (`bg-navy`, `text-gold`, `bg-primary`…). Accessible labels, keyboard focus, no colour-only state.

## Verification before you finish

```sh
export CARGO_HTTP_CAINFO="$CURL_CA_BUNDLE"   # required: TLS proxy CA for crates.io
cargo build && cargo clippy --all-targets -- -D warnings && cargo test <slice>
npx tsc --noEmit && npm run build
```

Each worktree uses its own Postgres database: `createdb`-equivalent via
`docker --context colima exec athenemy-pg createdb -U postgres athenemy_<slice>` and set
`DATABASE_URL=postgres://postgres:postgres@127.0.0.1:55432/athenemy_<slice>` in that worktree's `.env`
(copy `.env` from the main checkout). Run the dev server on port `80<NN>` (`SERVER_PORT`) if you need to.
Commit on your worktree branch with a clear message. Do not push. Do not run `cargo clean`.
