# 008 — Gap filling after parity merge

All seven slices are merged into `laravel-rust` (see 006/007). This round closes the gaps the
slice agents reported. Same conventions as `plans/007-slice-conventions.md`, with these changes:

- The whole app now exists; slices may read anything. Keep edits to other slices' files minimal and
  focused on the gap you own. Prefer adding new files.
- `npm run check` now passes repo-wide — keep it passing (`npx vp check --fix` on files you touch).
- `cargo test --test <file>` runs one test file (`cargo test name` only filters by test name).
- Wiring: `crate::actions::completion_hook::course_progress_changed` calls
  `learning::evaluate_completion`; it is live.
- E2E suite: `tests/e2e/*.spec.ts` (Playwright). Add/extend specs for new user-visible behaviour.
  Run locally against `cargo run` on your port (`E2E_BASE_URL=http://127.0.0.1:80NN`, also start
  `cargo run -- queue:work` if you need jobs) with `npx playwright test tests/e2e/<file>`.
- Migrations: new files only, named `2026_12_08_<NN>XXXX_<name>.rs` with your gap number NN.

| NN | Area | DB |
| --- | --- | --- |
| 21 | Enterprise & authorization | athenemy_enterprise |
| 22 | Content & storage | athenemy_content |
| 23 | Commerce & learning gaps | athenemy_commerce2 |
| 24 | Developer platform & automations | athenemy_platform |
| 25 | Assessment, social & calendar gaps | athenemy_learning2 |

Payment e2e against real Stripe is out of scope (user decision 2026-12-06).
