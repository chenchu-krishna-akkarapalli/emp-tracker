# UX Research & Behavioral Model — Employee Tracker

> Companion to `DESIGN_SYSTEM.md`. Every layout decision in the mockups
> (`dashboard-desktop.html`, `dashboard-mobile.html`) traces back to a rule on this page.
> Core promise: **all critical data at zero clicks, any action in ≤ 2 clicks, anything in the
> system in ≤ 3.**

---

## 1. Personas & Top Tasks (frequency-weighted)

| Persona | Daily top tasks | Frequency | Click budget |
|---|---|---|---|
| **Employee (ESS)** | Punch in/out · check leave balance · view payslip · log timesheet | 1–5×/day | **0–1 clicks** (punch is a persistent top-bar action; balances are on the zero-click dashboard) |
| **Manager** | Approve leave/expense/timesheet · team presence · pending reviews | 5–20×/day | **≤ 2 clicks** (inline approve/reject directly on dashboard cards — no detail-page detour) |
| **HR Admin** | Exceptions (attendance disputes, escalations) · pay-run status · onboarding progress | continuous | **≤ 2 clicks** to any exception via Action Queue |
| **Finance Auditor** | Claim audits · policy violations · export ledgers | weekly bursts | **≤ 3 clicks**, with saved filter presets at 1 click |
| **Executive** | eNPS / attrition / cost trends | weekly glance | **0 clicks** — the dashboard *is* the report |

**Design consequence:** the default screen is a *zero-query dashboard* — it answers the top
question of every persona before they touch anything (Doherty: answer first, ask second).

## 2. Behavioral Laws Applied

| Law | Application in this product |
|---|---|
| **Hick's Law** (choice ↑ ⇒ decision time ↑) | Primary rail shows max **8 grouped destinations**, not 23 modules. Child sidebar reveals module depth only after a domain is chosen (progressive disclosure). |
| **Fitts's Law** (big + close = fast) | Highest-frequency action (Punch / Approve) is the largest, most contrast-heavy control in its zone. Mobile actions live in the bottom **thumb zone**. |
| **Jakob's Law** (users expect convention) | Left rail + top bar shell mirrors the tools users already know; futurism lives in the *skin* (glow, glass, motion), never in the *layout grammar*. |
| **Miller's Law** (7±2 chunks) | KPI row is exactly 4 cards; child sidebar groups items in chunks of ≤ 5 under labeled headers. |
| **Doherty Threshold** (< 400 ms feels instant) | Optimistic UI on every action, reconciled by the Rust verdict; skeleton shimmer beyond 400 ms. |
| **Peak–End Rule** | Approvals end with a 250 ms glow-pulse confirmation — the action's "end" feels rewarding, not bureaucratic. |
| **Tesler's Law** | Complexity that can't be removed (statutory math, clearance matrices) is absorbed by the Rust core and *summarized* in UI chips ("Policy ✓", "LOP synced"), never re-asked of the user. |

## 3. Navigation Architecture (3 levels, never more)

```
Level 1 — LEFT ICON RAIL (always visible, 8 groups)
   ◆ Home          → zero-click dashboard
   ◆ People        → core-hr, recruitment, onboarding, exit-offboarding, documents
   ◆ Time          → attendance, leave, shifts, timesheets
   ◆ Money         → payroll, compensation, expense
   ◆ Growth        → performance, okr, lms
   ◆ Pulse         → engagement, helpdesk, collaboration
   ◆ Intelligence  → analytics, ai-monitoring
   ◆ Control       → rbac, workflow-automation, system settings

Level 2 — CHILD SIDEBAR (contextual, appears for the active group)
   e.g. Time → My Attendance · Team Roster · Leave Requests · Shift Patterns · Timesheets
   Collapsible; remembers state per group; badge counts = pending items.

Level 3 — PAGE TABS / SEGMENTS (inside the canvas)
   e.g. Leave Requests → Pending | Approved | History
```

- **Command palette (`Ctrl+K`)** bypasses all levels: any person, module, or action in
  ≤ 2 keystrokes + Enter. Power users never touch the rail.
- **Action Queue** (top-bar bell): every approval across all modules lands in one inbox,
  actionable inline. A manager clears their day without opening a single module.
- Max click depth audit: **every leaf page is reachable in ≤ 3 clicks** (rail → child item → tab).

## 4. Less-Clicks Patterns (the contract)

1. **Zero-click data:** KPI strip (headcount, present-today %, pending approvals, monthly
   burn), personal balances, team presence, and live charts render on Home with no input.
2. **Inline verdicts:** approve/reject buttons live on the request card itself — detail pages
   are for disputes only.
3. **Hover = preview, click = commit** (desktop): hovering a person/row shows a glance card;
   nothing navigates on hover.
4. **One control, both states:** futuristic switches show state *and* act on it (Live Sync,
   Privacy Mask, Focus Mode, Theme) — no settings page round-trip.
5. **Privacy Mask switch:** blurs salary/PII figures instantly (top-bar toggle) — built for
   the open-office shoulder-surf case; state persists per workstation.
6. **Saved lenses:** any filtered table can be pinned as a 1-click chip lens.

## 5. Mobile Behavioral Model

- **Bottom tab bar (5):** Home · Time · Approvals(badged) · Pulse · Me — matching the five
  highest-frequency mobile intents (punch, balance check, approvals, feed, payslip).
- **Thumb zone:** primary CTA (Punch In/Out) is a full-width glowing bar directly above the
  tab bar; destructive actions sit top-of-screen (deliberately *out* of the lazy zone).
- **Child nav → horizontal chip row** under the top bar (same data as desktop child sidebar).
- **Swipe right = approve, swipe left = reject** on queue cards, with undo snackbar (5 s).
- **Charts on mobile:** one metric per viewport width, horizontally swipeable, tooltips replaced
  by a scrub thumb; min touch target 44×44 px.

## 6. Trust & Zero-Trust Honesty (UX of security)

- The UI never fakes authority: a control the user's bitmask can't execute renders in a
  **locked state with the reason** ("Requires SANCTION_HIKE") instead of disappearing —
  predictability beats mystery (matches RBAC playbook: hidden ≠ protected).
- Native verdicts are the only success state; optimistic UI rolls back with an explicit
  "Reverted by core" toast on rejection.
- Audit-sensitive actions (exports, overrides) show a one-line consequence ("This export is
  logged") — friction proportional to risk.

## 7. Validation Plan & Telemetry KPIs

| Metric | Target | Source |
|---|---|---|
| Time-to-first-meaning (Home) | < 1.5 s | frontend perf mark |
| Clicks per approval | ≤ 2 (p90) | UI telemetry (local, anonymized, cohort ≥ 5) |
| `Ctrl+K` adoption (power users) | > 40% of navigations by week 4 | UI telemetry |
| Punch action duration | < 3 s door-to-done | attendance module |
| Rage-click / dead-click rate | < 1% | UI telemetry |

Telemetry obeys the same anonymity floor as `engagement` (no cohort < 5; no raw event export
without `EXPORT_RAW_DATA`).
