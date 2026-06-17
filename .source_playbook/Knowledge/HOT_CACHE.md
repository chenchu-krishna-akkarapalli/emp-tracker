# HOT_CACHE — Session-Critical Facts

> Read at session start. Keep under 50 lines — evict anything not needed *this week* to the wiki.

## Stack (do not re-derive)
- Tauri 2 + React 19 + TypeScript 5.8 + Tailwind CSS **4** (`@tailwindcss/vite`) + Vite 7, pnpm.
- **Online ecosystem (Docker):** Postgres 16 + Redis 7 + MinIO + Rust/axum hub (`server/`) + nginx web edge — `docker-compose.yml`, runbook `DOCKER.md`. Ports: web 8088 · server 127.0.0.1:8089 · pg 127.0.0.1:55432.
- Posture: **online-first, offline-resilient** — hub is source of record; Tauri local queues are signed buffers.
- Windows host; PowerShell shell semantics. ⚠️ Do not pipe Rust/TS sources through `Get-Content | Set-Content` — PS 5.1 mangles UTF-8; use the Edit/Write tools.

## Implementation state (2026-06-12 — 15 modules live)
- **Middleware pipeline:** `src-tauri/src/middleware/mod.rs` — AEGIS Gate trait + Firewall chain (G2 EnvelopeGate → G3 SanitizeGate → G5 auth → G7 audit). 137 tests pass.
- **SQLite schema version:** `PRAGMA user_version = 12`. Added in v12: `interns`, `login_device_logs` tables.
- **Postgres schema version:** migration `09_interns_and_device_logging.sql` — matches SQLite v12 tables.
- **Module registry:** `src/modules/registry.tsx` — 24 modules registered (15 live / 9 spec); spec modules render routing cards via `SpecView`.
- **Live modules (have View + Rust backend):** core-hr, rbac, workflow-automation, payroll, attendance, leave, shifts, timesheets, recruitment, onboarding, **interns**, exit-offboarding, documents, ai-monitoring, online-sync.
- **Spec modules (playbook only):** compensation, expense, performance, okr, lms, engagement, helpdesk, collaboration, analytics.
- **Interns module (NEW v12):** ACID CRUD + time-period extensions + intern→employee conversion; SMTP credential email dispatch on conversion; `InternsView.tsx` with Autodesk-style UUID detail panel.
- **Login Device Fingerprinting (NEW v12):** `login_local` captures OS/CPU/RAM + IP + geolocation (lat/lng via browser API); logged to `login_device_logs`; graceful NULL fallback if browser denies location.
- **Component library:** `src/components/ui.tsx` (Switch, GlassCard, Chip, ToastBox, AuroraButton, GhostButton, KpiTile) + `src/components/charts.tsx` (Sparkline, RadialGauge, PulseBars).
- Native seeds: EMP-0001 (mask 0b0011) / EMP-9000 (mask 0b1111). Three intern seeds: Alice Chen, Marcus Davis, Priya Patel.
- Type parity: ts-rs exports to `src/types/` via `cargo test export_bindings`.

## Non-negotiable invariants
1. `.tsx` = presentation only. Validation, math, authz, crypto → Rust core.
2. Every IPC command passes the firewall gate chain in `.source_playbook/Middleware/plan.md` **before** business logic.
3. Bitmask clearance check on every command (`*Clearance::*` / `ESSAccessControl::*`).
4. Encrypted SQLite + append-only audit ledger for every mutation (`timestamp, actor_id, field, before_hash, after_hash`).
5. Aggregate queries on people data: minimum cohort of 5 (anonymity floor).

## Canonical module pairing
- Frontend: `src/modules/<id>/` · Native: `src-tauri/src/modules/<id>.rs` · Types: `src/types/<id>.ts`.

## Archival
- Snapshots live in `archives/` (root), registered in `archives/MANIFEST.md` with SHA-256. Latest: `source_playbook_2026-06-11_2155.zip`.
- ⚠️ Create snapshots ONLY via `archives/New-PlaybookArchive.ps1`.

## Active follow-ups
- **Spec → Live:** Next candidates by priority: `compensation` (CTC math), `expense` (claims workflow), `performance` (appraisals), `helpdesk` (tickets).
- All 23 core playbooks have been restructured with Zoho HRMS feature parity and hybrid sync constraints. ✅
