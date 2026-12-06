# Athenemy Design System — Scholarly Ledger

This is the locked design system for Athenemy. Read it before you build or restyle any page. Pages share this system; they do not each invent their own. If a page needs something this file doesn't allow, amend the file first.

Tokens live in [`resources/css/tokens.css`](resources/css/tokens.css) and are mapped to Tailwind utilities in [`resources/css/app.css`](resources/css/app.css). Shared primitives live in [`resources/js/components/ui/`](resources/js/components/ui/).

## Direction

Calm, scholarly, trustworthy. The product should read like a well-kept ledger on warm paper: plain Poppins type in navy ink, with structure from thin rules and whitespace rather than boxes. It is a working LMS, not a mythology site. The Athena idea lives in the logo mark and nowhere else.

Genre: editorial, applied to product UI.

## Page families

| Family    | Routes                                        | Shape                                                                                                                               |
| --------- | --------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| Marketing | `/`, `/courses`, `/courses/{slug}`, `/pricing`, `/about` | Large display heading, a short paragraph, one primary action, then a ruled list or grid. No full-bleed navy slabs.            |
| App       | `/dashboard/**`, `/learn/**`                  | Light paper sidebar, `PageHeader`, then `Section` blocks separated by rules. Cards only for forms, framed tools and side panels.     |
| Reading   | Lessons, pages, discussions                   | `.prose-lesson` at about 70 characters per line, gold rule on block quotes.                                                         |
| Auth      | `/login`, `/register`, password flows         | Navy panel with the quote (5/12 width), form on paper (7/12 width).                                                                 |
| Portals   | `/p/**`                                       | Use the organisation's own colours through `portal-theme.tsx`. The system's type and spacing still apply.                           |

## Colour

OKLCH throughout. The brand is two colours, used sparingly:

| Token            | Value                    | Role                                                                    |
| ---------------- | ------------------------ | ----------------------------------------------------------------------- |
| `--background`   | `oklch(98.4% 0.007 85)`  | Warm ivory paper, the page background                                   |
| `--paper-2`      | `oklch(96.6% 0.01 85)`   | Sidebar, table heads, thumbnails without images                         |
| `--card`         | `oklch(99.6% 0.003 85)`  | Form panels and framed tools                                            |
| `--foreground`   | `oklch(21% 0.06 262)`    | Navy ink for text                                                       |
| `--muted-foreground` | `oklch(47% 0.03 262)` | Secondary text (≥ 4.5:1 on paper)                                       |
| `--border`       | `oklch(90.5% 0.012 85)`  | Hairline rules                                                          |
| `--navy`         | `oklch(21% 0.075 262)`   | Primary buttons, avatar discs, the auth panel                           |
| `--gold`         | `oklch(76% 0.14 86)`     | Progress fills, the current-page marker, active tab underline, certificates |
| `--gold-ink`     | `oklch(50% 0.1 80)`      | Gold when it has to be text or an icon on paper                         |

Status colours come in pairs: an ink for text and icons, and a soft wash behind it. The pairs are `success`, `warning`, `destructive` and `info`. Use `text-success`, `bg-warning-soft` and so on. **Never use raw Tailwind palette colours** (`emerald-*`, `amber-*`, `red-*`, `slate-*`) in app code.

**Gold discipline.** Gold covers at most about 5 % of any viewport. It is never a button fill outside ceremonial moments (certificates, upgrade), never body text, and never decoration.

Dark mode exists only for public portals that opt into it. The dashboard stays on paper.

## Typography

One family, plain and friendly: **Poppins** for everything, with **Geist Mono** only for code.

| Role | Face | Use |
| --- | --- | --- |
| Headings | Poppins 600 | `h1`, section `h2`, card titles, stat numerals, course titles in lists, the wordmark. Tracking −0.02em. |
| Body and UI | Poppins 400 / 500 | Copy, forms, tables, labels, buttons. |
| Code | Geist Mono (variable) | Codes, IDs, API paths, certificate numbers. |

The fonts are self-hosted with `@fontsource/poppins` (weights 400, 500 and 600) and `@fontsource-variable/geist-mono`, so pages make no third-party font requests. The `font-serif` utility maps to the heading role, which is also Poppins. It is kept as a semantic hook for headings so the face can change in one place.

Sizes:

| Element | Size and leading |
| --- | --- |
| Page title (`PageHeader`) | 1.75–2rem, leading 1.2 |
| Marketing display | 2.25–3.75rem, leading 1.1 |
| Section heading (`Section`, `CardTitle`) | 1.125rem |
| Labels and UI | 0.8125–0.875rem, weight 500 |
| Body | 0.9375–1rem |
| Reading copy | 1rem, leading 1.75 |

Rules:

- No italic headings.
- No uppercase tracked eyebrows. Use a plain muted line above the title, or nothing.
- Headings use weight 600. Never use 700+ in product UI.

## Space and shape

- 4-point spacing. App pages use `py-8`–`py-12` page padding and `mb-12` between sections. Marketing heroes use `pt-16`–`pt-24`.
- Radius is `--radius` (0.375rem) for controls and cards. Badges use `rounded-sm`.
- No shadows on cards. Borders and rules carry structure.
- Never nest a card inside a card. Inside a card, use rules.

## Components

- **Button.** Navy fill is the default. `outline` is the secondary action. `link` is an underlined text action for "View all" style links. `gold` is ceremonial only. Height is 36px by default.
- **Section.** A rule (`border-foreground/70`) above an `h2` with optional actions on the right. This is the default container on app pages.
- **Stat.** A dark rule above a muted label and a large numeral. Stats are not cards.
- **Badge.** Soft status wash with a status ink, small radius, no ring.
- **Table.** Paper-2 head row, hairline rows, wrapped in a focusable scroll region.
- **Tabs and segmented filters.** Underline with gold on the active item for navigation. Use an ink-filled pill only for genuine mode switches (Day/Week/Month).
- **Sidebar item.** The active item gets a card background, a hairline ring and a 2px gold bar on the left edge.
- **Empty state.** Dashed rule, a round icon well, a title and one action.
- **Course card.** No frame. A thumbnail, or a paper tile with a gold rule and the title initial. Below it, the title and a muted meta line (level · duration · price).

## Mobile

Every page must work at 320, 375, 414 and 768px with no sideways page scroll.

- **Grids:** direct children of `.grid` get `min-width: 0` globally, so long words and wide tables can't stretch a column.
- **Wide content:** tables and similar blocks scroll inside their own region (`Table`). Tab strips use `TabNav`, which scrolls, runs to the screen edge on phones, and fades where more is hidden.
- **Tap targets:**
  - Buttons are 44px tall below `sm` and 36px from `sm` up.
  - Text fields are 16px text and 44px tall on phones, so iOS doesn't zoom in on focus.
  - Sidebar rows have 10px vertical padding on phones.
- **Headers:**
  - The public header shows the logo, Log in, Get started and a menu button.
  - The app header is a sticky bar with a drawer. The drawer closes on navigation and on Escape, locks page scroll while open, and respects the safe-area insets.
- **Rows that carry actions** (curriculum, lists) wrap. The title gets the full width and the actions drop below it. Don't truncate the title.
- **Calendar** opens in Agenda view below 640px.

## Motion

- 150–240ms, `cubic-bezier(0.16, 1, 0.3, 1)`.
- Animate colour, opacity and transform only.
- Buttons press down 1px on `:active`.
- `prefers-reduced-motion` collapses every transition to 1ms.
- The focus ring shows instantly; it is never animated.

## Microinteractions

- Success is silent or a single flash line. There are no celebratory toasts.
- Destructive actions use the destructive button, and ask for confirmation only when they cannot be undone.
- Pending forms show the button label change ("Saving…") and `aria-busy`, never a full-page spinner.

## Accessibility

- WCAG AA contrast. `--muted-foreground` on `--background` passes 4.5:1, and gold is never used as small text on paper (use `--gold-ink`).
- Every control has a visible `:focus-visible` ring (`--ring`, offset from the paper).
- Icon-only controls need accessible names.
- The current page is marked with `aria-current`.

## Voice

Calm, capable and direct. Use practical LMS language and clear task labels. No mythology puns, no inflated SaaS claims, no invented numbers. A status message says what happened and what to do next.

## Logo

A clean vector mark (the gold crest on navy, `public/athenemy-mark.svg`) beside the "Athenemy" wordmark in Poppins 600. On paper the wordmark is navy ink; on navy it is gold. Keep the mark flat: no gradients, glow, bevels or mockups.

## Anti-patterns

- Stacks of bordered cards as page structure.
- Uppercase letter-spaced eyebrows above every heading.
- Full-bleed navy hero slabs on app or catalogue pages.
- Gold icons or gold button fills used as decoration.
- Raw Tailwind palette colours instead of status tokens.
- Generic four-up icon feature grids.
- Placeholder thumbnails that repeat the same icon.
- Decorative Greek borders, meanders, statues, marble or mythology scenes.

## Exports

### Tailwind v4 (`resources/css/app.css` `@theme inline`)

The colour tokens map to `bg-*`, `text-*` and `border-*` (`paper-2`, `navy`, `gold`, `gold-ink`, plus `success`, `warning`, `destructive` and `info` each with a `-soft` wash). `font-serif` (the heading role) and `font-sans` both map to Poppins. `font-mono` maps to Geist Mono.

### shadcn/ui compatibility

The variable names follow the shadcn convention (`--background`, `--foreground`, `--primary`, `--muted`, `--border`, `--ring`, `--radius`), so shadcn-style components drop in without remapping.
