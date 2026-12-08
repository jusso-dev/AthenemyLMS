# 006 — Laravel Rust port

Branch: `laravel-rust`. Reference Next.js code: `../AthenemyLMS-next-ref` (worktree of `main` @ 4f3fa71).

Framework: `laravel-rust` 0.2.0 (beta). Docs bundled at
`~/.cargo/registry/src/index.crates.io-*/laravel-rust-0.2.0/docs`. Skills in `.agents/skills/`.

## Decisions

- Auth: Laravel built-in session auth (Clerk removed).
- Data: fresh Postgres + seeders. Integer `id()` keys, snake_case tables.
- Postgres `String[]` columns become `jsonb` arrays.
- Frontend: Inertia v3 + React + Tailwind v4, design tokens from `DESIGN.md` (navy `#071A3D`, gold `#D4AF37`).
- Storage: S3-compatible disk (R2/MinIO) with local disk fallback.
- Background work: Laravel database queue + scheduler replaces the custom PG worker.

## Phases

1. Foundation — migrations, models, auth, layout, seeders. 
2. Parity slices — catalogue, enrolment/learning, authoring, assessments, certificates, orgs/invites/portal, commerce/Stripe, developer API/webhooks, automations, analytics, SCORM, social.
3. Homelab deploy (Docker, port 8460) + Playwright e2e of all journeys.
4. Open issues (#59, #53, #52, #51, #50, #49, #48, #47, #43, #41, #40, #39, #38, #37, #31).
5. Moodle-plus features in batches (gradebook, activity completion, groups, calendar, badges, competencies, forum/assignment/workshop activities, reports), redeploy + retest per batch.

## Status

- [x] Scaffold in repo root
- [x] Foundation (auth, shell, deploy, e2e harness; homelab live at http://192.168.1.19:8460, Mailpit :18460)
- [ ] Parity slices (7 subagents in worktrees)
