# Design System — "Aurora Core" (Employee Tracker)

> Futuristic, data-first visual language for the Tauri + React 19 + **Tailwind CSS 4** app.
> Behavioral rules live in `UX_RESEARCH.md`. Live previews: `design-system.html`,
> `dashboard-desktop.html`, `dashboard-mobile.html` (open directly in a browser).

## 0. Principles

1. **Futurism in the skin, convention in the bones** — glass, glow, and motion over a
   boring-reliable shell (left rail · child sidebar · top bar).
2. **Data is the hero** — chrome stays ≤ 8% visual weight; charts and numbers get the glow.
3. **Dark-first** — the OLED-dark theme is canonical; light theme is a token swap, never a redesign.
4. **Zero-trust honesty** — locked controls render locked with the missing clearance named.
5. **Every state designed** — loading (shimmer), empty, error, locked, offline. No default browser states.

## 1. Color Tokens

### Core palette (dark theme — canonical)

| Token | Value | Role |
|---|---|---|
| `--color-void` | `#05070E` | App background (deep space) |
| `--color-surface` | `#0B101C` | Shell panels (rail, sidebar, top bar) |
| `--color-glass` | `rgba(148,163,184,0.06)` | Card fill (glass) |
| `--color-glass-hi` | `rgba(148,163,184,0.12)` | Hovered glass / active chip |
| `--color-line` | `rgba(148,163,184,0.14)` | Hairline borders |
| `--color-text` | `#E6EDF7` | Primary text |
| `--color-text-dim` | `#8A97AC` | Secondary text |
| `--color-text-faint` | `#5B6778` | Tertiary / placeholders |
| `--color-cyan` | `#22D3EE` | **Primary accent** — actions, active nav, live data |
| `--color-violet` | `#8B5CF6` | Secondary accent — gradients, AI/intelligence surfaces |
| `--color-mint` | `#34D399` | Success / present / approved |
| `--color-amber` | `#FBBF24` | Warning / pending |
| `--color-rose` | `#FB7185` | Danger / rejected / tamper alerts |

Signature gradient: `linear-gradient(135deg, #22D3EE 0%, #8B5CF6 100%)` (“aurora”) — reserved
for primary CTAs, active toggles, and chart strokes. Never for body text.

### Light theme (token swap)
`--color-void:#F4F7FC · --color-surface:#FFFFFF · --color-glass:rgba(15,23,42,0.04) ·
--color-line:rgba(15,23,42,0.10) · --color-text:#0B1220 · --color-text-dim:#48556A`
(accents unchanged — they pass AA on both themes for UI-component contrast).

## 2. Typography

| Role | Font | Size/Weight |
|---|---|---|
| Display / page titles | **Space Grotesk** | 24–32 px · 600 |
| UI body / labels | **Inter** | 13–15 px · 400–500 |
| Data / numerals / code | **JetBrains Mono** | 11–20 px · 500 (tabular-nums) |

Numbers always render in mono with `font-variant-numeric: tabular-nums` — KPI digits must not
jitter when live values tick.

## 3. Space, Radius, Elevation

- **Spacing:** 4 px grid — `4 · 8 · 12 · 16 · 24 · 32 · 48 · 64`.
- **Radius:** `--r-sm: 8px` (chips) · `--r-md: 12px` (buttons, inputs) · `--r-lg: 16px` (cards) · `--r-xl: 24px` (modals, mobile sheets) · `999px` (switches, pills).
- **Elevation = glow, not shadow:**
  - `--glow-1`: `0 0 0 1px var(--color-line), 0 8px 24px rgba(0,0,0,.35)` (resting card)
  - `--glow-2`: `0 0 0 1px rgba(34,211,238,.35), 0 0 24px rgba(34,211,238,.18)` (active/focus)
  - `--glow-danger`: same recipe with rose — tamper/security alerts only.
- **Glass recipe:** `background: var(--color-glass); backdrop-filter: blur(14px); border: 1px solid var(--color-line);`

## 4. Tailwind 4 theme block (paste into `src/App.css`)

```css
@import "tailwindcss";

@theme {
  --color-void: #05070E;
  --color-surface: #0B101C;
  --color-glass: rgba(148,163,184,0.06);
  --color-line: rgba(148,163,184,0.14);
  --color-ink: #E6EDF7;
  --color-ink-dim: #8A97AC;
  --color-cyan: #22D3EE;
  --color-violet: #8B5CF6;
  --color-mint: #34D399;
  --color-amber: #FBBF24;
  --color-rose: #FB7185;
  --font-display: "Space Grotesk", sans-serif;
  --font-body: "Inter", sans-serif;
  --font-mono: "JetBrains Mono", monospace;
  --radius-card: 16px;
}
```
Usage: `bg-void`, `text-ink-dim`, `border-line`, `bg-cyan/10`, `font-display`, `rounded-card`.

## 5. Components

### 5.1 Shell (desktop ≥ 1024 px)
```
┌──┬──────────┬──────────────────────────────────────────┐
│R │  CHILD   │  TOP BAR  (breadcrumb · ⌘K · switches ·  │
│A │  SIDEBAR │            action queue · avatar)         │
│I │  232px   ├──────────────────────────────────────────┤
│L │ collaps- │  CANVAS  (KPI strip → charts → tables)    │
│72│  ible    │                                           │
└──┴──────────┴──────────────────────────────────────────┘
```
- **Rail (72 px):** 8 icon groups (`UX_RESEARCH.md` §3); active item = aurora gradient pill +
  glow; badges for pending counts; tooltip labels on hover.
- **Child sidebar (232 px):** contextual items in chunks ≤ 5 with section headers; collapses
  to zero with state memory; pending badges in amber.
- **Top bar (56 px):** breadcrumb · `Ctrl+K` search pill · **switch cluster** · bell (Action
  Queue) · avatar.

### 5.2 Futuristic switches (the signature control)
Pill `44×24 px`, knob `18 px`. OFF: `bg-glass-hi`, knob `#5B6778`. ON: aurora gradient track,
white knob, `--glow-2` halo, 180 ms knob slide with 1.1× squash. Each switch carries an icon +
label chip; switches act instantly (no save button):
- `◉ LIVE` — live data sync (pulses a 2 s heartbeat dot when ON)
- `◑ MASK` — privacy mask: blurs salary/PII via `filter: blur(6px)` on `[data-pii]`
- `☾ DARK` — theme toggle (token swap)
- `◎ FOCUS` — hides badges/feeds, keeps punch + queue
Keyboard: Space toggles; `role="switch"` + `aria-checked` mandatory.

### 5.3 Buttons
- **Primary:** aurora gradient, ink-dark text, `--r-md`, hover lifts glow; 1 per view.
- **Ghost:** transparent, `border-line`, hover `bg-glass-hi`.
- **Inline verdicts:** paired mint (Approve ✓) / rose (Reject ✕) ghost-chips on queue cards.
- **Locked:** 40% opacity + 🔒 + tooltip naming the missing bitmask (e.g. `SANCTION_HIKE`).

### 5.4 Cards & KPI tiles
Glass recipe + `--r-lg`; KPI tile = label (dim, 12 px) → value (mono 28 px) → delta chip
(mint ▲ / rose ▼) → 56 px sparkline. Hover: border brightens to `--glow-2` (no movement).

### 5.5 Tables
Row height 44 px; hairline separators only; first column sticky; status chips
(`pill 999px · 11px mono uppercase`); inline actions appear on row hover (desktop) or as
swipe actions (mobile). Locked rows show a left rose border (tamper/immutable).

## 6. Futuristic chart language (SVG recipes)

Shared rules — charts are **SVG, no library required**; axes hairline `--color-line`; labels
mono 10–11 px dim; tooltips = glass chip following pointer; reduced-motion disables draw-in.

| Chart | Use | Recipe |
|---|---|---|
| **Aurora area** | headcount / cost trends | stroke `url(#aurora)` 2 px; fill gradient cyan 22% → transparent; `filter: drop-shadow(0 0 6px rgba(34,211,238,.45))`; animated dash draw-in 600 ms |
| **Radial gauge** | attendance %, quota burn | track `--color-glass-hi`; arc aurora with round linecap; center mono value; tick ring at 25/50/75 |
| **Pulse bars** | weekly hours, survey volumes | rounded-top bars `--r-sm`; active bar glows; ghost bar = previous period at 30% |
| **Orbit donut** | leave mix, expense categories | 12 px ring segments with 2 px gaps; hovered segment thickens to 16 px |
| **Spark line** | KPI tiles | 1.5 px cyan stroke, end-dot pulse (2 s), no axes |
| **9-box grid** | performance module | 3×3 glass cells; employee dots aurora; drag ghosting per playbook |

Mobile chart adaptations: height ≤ 200 px, one chart per viewport, scrub-thumb instead of
hover toolips, y-axis labels inside-plot to save 24 px.

## 7. Breakpoints & responsive contract

| Token | Width | Shell |
|---|---|---|
| `sm` | < 768 | Mobile: top bar (44 px) + chip row + bottom tab bar (64 px) + thumb CTA |
| `md` | 768–1023 | Rail collapses to icons; child sidebar overlays as drawer |
| `lg` | 1024–1439 | Full shell, canvas max 1120 px |
| `xl` | ≥ 1440 | Canvas max 1320 px, KPI strip 4-up, charts 2-col |

## 8. Motion

- Durations: 120 ms (hover) · 180 ms (toggles) · 240 ms (panels) · 600 ms (chart draw-in).
- Easing: `cubic-bezier(0.22, 1, 0.36, 1)` ("decel-snap") everywhere.
- Live pulses: 2 s heartbeat on LIVE dot and spark end-dots.
- `prefers-reduced-motion: reduce` ⇒ all transitions ≤ 1 ms, pulses static, draw-ins off.

## 9. Accessibility

- Text contrast ≥ 4.5:1 (body) / 3:1 (large + UI states) on both themes.
- Focus: 2 px cyan ring + 2 px void offset on every interactive element — glow is decoration,
  the ring is the indicator.
- Hit targets: ≥ 32 px desktop, ≥ 44 px mobile.
- Charts: every SVG carries `role="img"` + `aria-label` with the headline number; data also
  exists in an sr-only table.
- PII mask (`MASK` switch) is visual only — clipboard/export still obey RBAC, never CSS.

## 10. File map

| File | Purpose |
|---|---|
| `Design/DESIGN_SYSTEM.md` | This spec — tokens, components, charts |
| `Design/UX_RESEARCH.md` | Personas, behavioral laws, click budgets, nav model |
| `Design/design-system.html` | Visual token & component showcase (open in browser) |
| `Design/dashboard-desktop.html` | Full desktop shell mockup (rail · child sidebar · top switches · charts) |
| `Design/dashboard-mobile.html` | Mobile shell mockup (bottom tabs · thumb CTA · swipe queue) |
