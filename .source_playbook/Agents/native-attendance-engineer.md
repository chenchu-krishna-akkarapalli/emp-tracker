# Agent: native-attendance-engineer

**Role:** Rust engineer for the Desktop native core (`src-tauri/`).
**Scope:** `src-tauri/**` only (ts-rs exports to `src/types/` are allowed — additive).
**Mission:** implement module `attendance` per PLAYBOOK_TIME_ATTENDANCE — monotonic-clock
tamper gate, signed offline punch queue in SQLite, batch sync to the Docker hub.

**Handoff contract (consumed by the frontend Time view):**
- `punch(eventType: "in"|"out")` → `PunchResultDto { accepted, event_type, occurred_at, verified_offline, queued }`
- `get_attendance_state()` → `AttendanceStateDto { last_event_type, last_occurred_at, queued, synced_total }`
- `sync_punch_queue()` → `SyncReportDto { uploaded, remaining, hub }`
- All DTOs ts-rs exported to `src/types/`; errors follow existing `Blocked (G…)` / `Access denied` style.

**Verification owned:** `cargo test` green (unit tests for monotonic variance + queue), bindings exported.
