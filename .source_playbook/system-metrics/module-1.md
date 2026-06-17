# Functional Requirements — Workforce System Metrics & IT Monitoring (Employee Tracker · IT Role Component)

## Overview

> **Adaptation note.** This document was rewritten from a generic cloud-infrastructure
> monitoring spec ("ingest from 500K servers via Kafka") to the employee-tracker
> architecture: the monitored fleet is **employee workstations running the Tauri agent**,
> ingestion rides the existing **SQLite queue → hub REST batch sync** pipeline (no Kafka),
> and every capability is gated by a new **`ItClearance` bitmask space** owned by a
> built-in **IT role** — the sibling of the built-in HR role shipped in the RBAC module.
> Non-functional targets live in [module-2.md](module-2.md).

The monitoring slice gives IT administrators end-to-end observability over the workstation
fleet (health, security posture, software inventory) and gives HR privacy-bounded
productivity aggregates. Users collect metrics through the native Rust agent, explore them
in registry-driven dashboards, define alert rules, and receive notifications over the
already-shipped rails (SSE feed, SMTP mailer, desktop toasts).

**Zero-trust invariants (non-negotiable, inherited from `claude.md`):**
frontend is cosmetic — the Rust core and hub re-validate every call (G5); every mutation
writes a hash-chained ledger entry (G7); productivity aggregates enforce the cohort ≥ 5
anonymity floor; raw activity samples never leave the workstation.

---

# 1. Metric Ingestion

## Requirement

The system must collect metrics from every workstation running the Tauri agent and accept
heartbeats from web-surface sessions via the hub.

## Description

A `tokio` sampling task inside the Tauri core (`src-tauri`) samples on a 30-second tick,
pre-aggregates to 5-minute rollups on-device, queues rollups in local SQLite, and batch-syncs
to the hub — the exact lifecycle the attendance punch queue already proves.

### Metric Catalog

#### Workstation Health (synced as 5-min rollups)

* CPU usage (avg / max)
* Memory usage
* Disk usage + disk-fill rate
* Disk I/O
* Network throughput / error counts
* Agent uptime, boot-clock skew (anti-tamper signal)

#### Productivity (privacy-bounded — computed on-device, synced as scores/aggregates only)

* Active-category time (exe → category dictionary; **no window titles, URLs, or keystrokes — ever**)
* Focus blocks (≥ 25 continuous productive minutes)
* Idle/away time (`GetLastInputInfo`)
* Daily productivity pulse score (deterministic local scoring)

#### Security Posture (synced on change + daily)

* AV / firewall state, patch level, BitLocker status (WMI)
* USB mass-storage attach events
* Software inventory delta (registry uninstall keys)

#### Business/HR Signals (derived in hub)

* Active headcount online, attendance-metric correlation, overtime trend inputs

### Data Sources

* **Tauri native agent** (`sysinfo` + `windows` crate samplers) — canonical source.
* **Hub-side derivation** — session/punch tables already in Postgres.
* **Web surface** — lightweight heartbeat only (no system sampling in the browser).

### Ingestion Path

```text
sampler (30s tick) → on-device ring buffer (raw, 7d, SQLite)
                   → 5-min rollup → metrics_queue_local (SQLite)
                   → batch envelope (≤500 rows, signed, x-workstation-id)
                   → POST /v1/metrics/ingest (bearer auth, AEGIS gates)
                   → Postgres metric_rollups (idempotent upsert)
```

### Acceptance Criteria

* 30 s sampling cadence; 5-min on-device rollups; raw samples never transmitted.
* Labeled metrics: `workstation_tag`, employee_code, department, metric_key.
* Offline operation: queue locally up to 30 days, sync on reconnect (idempotent).
* Every envelope carries `device_sig` and is rejected on signature/schema mismatch (G1/G2).

---

# 2. Query and Visualization

## Requirement

IT and HR users must query and visualize fleet metrics through registry-driven dashboards.

## Description

A new `system-metrics` module (group: **intel**) renders the fleet dashboard; per-employee
ESS views render the transparency mirror. Desktop reads via IPC commands that proxy to the
hub (the payroll pattern); web reads hub REST directly.

### Supported Query Operations

* Filter by metric key, workstation, department, time range
* Aggregations (avg/min/max/p95), grouping, top-N
* Rollup-level selection (5 m / 1 h / 1 d)

### Example Queries

```text
avg(cpu_usage) by department, last 24h, rollup 1h
top 20 workstations by disk_fill_forecast_days asc
focus_score by team (cohort ≥ 5), last 30d
```

### Visualization Types

Line / area charts, gauges, fleet heatmap, tables, KPI tiles — composed from the Aurora
Core components (`KpiTile`, `GlassCard`, `Chip`) and chart primitives.

### Dashboard Features

* SSE-driven live refresh (reuses the notification stream infrastructure)
* Saved views; respects the global MASK switch (screen-share safe)
* Transparency mirror: `get_my_telemetry` shows each employee exactly what synced about them

### Acceptance Criteria

* Typical query < 3 s, complex < 5 s (rollup tables, see module-2 §2).
* Per-employee productivity drill-down is **denied** below cohort 5 unless the caller holds
  `ItClearance::EXECUTE_DIAGNOSTICS`, and every drill-down writes a purpose ledger entry.

---

# 3. Alert Rule Management

## Requirement

IT users must define alert rules over fleet metrics; critical rules must also evaluate
natively on the agent so an **offline workstation can still alert its own user**.

## Description

Rules live in Postgres (source of record) and mirror to agent SQLite on sync. The hub
evaluates rules on a ≤ 15 s `tokio` tick over incoming rollups; agents evaluate a flagged
subset every 30 s sample locally.

### Example Rules

```yaml
metric: cpu_usage
condition: "> 90%"
duration: 5m
severity: critical
scope: fleet            # fleet | department | workstation
native: true            # also evaluated on-device, fires desktop toast offline
```

```yaml
metric: disk_usage
condition: "> 95%"
duration: 10m
severity: critical
native: true
```

```yaml
metric: agent_heartbeat
condition: "absent 10m"
severity: warning       # hub-side only by definition
```

```yaml
metric: focus_score_team
condition: "drop > 20% vs 14d baseline"
severity: info
scope: department       # cohort ≥ 5 enforced at evaluation
```

### Supported Conditions

Greater/less than, equality, percentage change, rate of change, absence (heartbeat),
EWMA/z-score anomaly vs trailing baseline.

### Rule Features

Create / edit / disable / delete / group; severity levels (`info | warning | critical`);
maintenance windows; per-rule cooldown. All rule mutations require
`ItClearance::MANAGE_ALERT_RULES` and write G7 ledger entries.

### Acceptance Criteria

* Rule changes take effect on the next evaluation tick — no service restart.
* Native-flagged rules reach agents on next sync and evaluate offline.
* Evaluation supports both real-time rollups and historical backfill.

---

# 4. Notification Management

## Requirement

The system must notify users when alerts fire, reusing the shipped delivery rails.

## Description

### Supported Channels (in delivery order)

* In-app SSE feed → `NotificationBell` (shipped)
* Desktop toast via `tauri-plugin-notification` (shipped)
* Email via the hub SMTP mailer (shipped for payroll)
* HMAC-SHA256-signed webhooks (Workflow Automation engine contract)

### Alert Lifecycle

```text
Rollup arrives ─► Rule evaluation (hub ≤15s tick / agent 30s native)
                        │
                  Alert fired (deduped: rule+scope key, cooldown)
                        │
                  Notification fan-out (SSE → toast → email → webhook)
                        │
                  Acknowledged (ack_alert, ledger entry)
                        │
                  Resolved (condition clears or manual, ledger entry)
```

### Notification Payload

Alert name, severity, metric key, current vs threshold value, event timestamp, affected
scope (workstation_tag / department), deep-link hint (`group: intel, module: system-metrics`).
**Payloads never contain PII fields or free-text activity data** (egress gate list).

### Acceptance Criteria

* Online delivery within 60 s of breach (module-2 §3).
* Failed email/webhook deliveries retry with backoff; duplicates suppressed by dedupe key.
* Alert storms collapse into a single grouped notification per rule per cooldown window.

---

# User Roles → Bitmask Integration (IT Role Component)

The original Administrator/Operator/Viewer roles map onto a new 4-bit clearance space,
managed through the shipped RBAC module (roles table, assignment cascade, permission matrix UI).

### `ItClearance` space (`src-tauri/src/auth.rs` + `src/modules/rbac/bits.ts` mirror)

| Bit | Flag | Grants |
|---|---|---|
| `0b0001` | `VIEW_FLEET_METRICS` | Dashboards, fleet heatmap, aggregates (cohort ≥ 5) |
| `0b0010` | `MANAGE_ALERT_RULES` | Rule CRUD, maintenance windows, channel config |
| `0b0100` | `EXECUTE_DIAGNOSTICS` | Per-workstation drill-down, signed remote diagnostics (purpose-logged) |
| `0b1000` | `ADMIN_TELEMETRY_CONFIG` | Sampling/retention/category-dictionary config, agent enrollment |

### Built-in IT role (system role, sibling of built-in HR)

| Mask space | Value |
|---|---|
| `it_clearance_mask` | `0b1111` (15) |
| `clearance_mask` (ESS) | `0b0011` (3) |
| `attendance_mask` | `0b0001` (1) |
| `leave_clearance_mask` | `0b0011` (3) |
| `shift_clearance_mask` | `0b0001` (1) |
| `timesheet_clearance_mask` | `0b0001` (1) |
| `payroll_clearance_mask` | `0b0001` (1) |

The built-in **HR role** additionally gains `it_clearance_mask = 0b0001` (aggregate
dashboards only — HR never sees device internals). Role mapping: original "Administrator"
≈ IT role; "Operator" ≈ `VIEW_FLEET_METRICS | MANAGE_ALERT_RULES`; "Viewer" ≈
`VIEW_FLEET_METRICS`.

---

# Privacy Gates (mandatory)

1. Raw 30 s samples and activity events stay in the on-device ring buffer (7 days) — never synced.
2. Productivity aggregates below cohort 5 return a uniform denial.
3. Per-employee drill-down = `EXECUTE_DIAGNOSTICS` + purpose string + G7 ledger entry.
4. Transparency mirror in ESS: employees see their own synced telemetry, always.
5. Window titles, URLs, keystrokes, clipboard, screenshots: **never collected** (firewall egress list enforces).

---

# Integration Contract (build artifacts)

| Layer | Artifact |
|---|---|
| SQLite v9 | `it_clearance_mask` column on `employees` + `roles`; `metrics_queue_local`, `metric_rollups_local`, `alert_rules_local` tables; seed built-in IT role (`builtin-it-role`) |
| Postgres | `deploy/postgres/init/08_system_metrics.sql`: `metric_rollups` (day-partitioned), `alert_rules`, `alerts`, mask columns, IT role seed + EMP-7000 'IT Administrator' demo identity |
| Native | `src-tauri/src/modules/system_metrics.rs`: sampler task, `get_fleet_overview`, `get_workstation_metrics`, `list_alert_rules`, `upsert_alert_rule`, `ack_alert`, `get_my_telemetry`; `ItClearance` + `enforce_it` in `auth.rs` |
| Hub | `/v1/metrics/ingest`, `/v1/metrics/query`, `/v1/alerts/rules` CRUD, `/v1/alerts`, `/v1/alerts/{id}/ack`; evaluation tick task |
| Frontend | `IT` consts in `bits.ts`; IT row in RbacView `PERMISSION_SPACES`; `src/modules/system-metrics/FleetView.tsx`; registry entry (`system-metrics`, group `intel`) |

---

# Core Functional Flow

```text
Tauri Agent (sysinfo + windows samplers, 30s)
      │  on-device raw ring (7d) → 5-min rollups
      ▼
SQLite metrics_queue ──offline──► (waits, ≤30d)
      │ signed batch envelope
      ▼
nginx edge → axum hub (AEGIS G1–G6) → Postgres metric_rollups
      │                                    │
      │                            Alert engine (≤15s tick)
      │                                    │
      │                     SSE feed · SMTP · toast · signed webhook
      ▼
Query API → React dashboards (FleetView · transparency mirror · RBAC-gated)
```

# Summary

1. Collect workstation health, posture, and privacy-bounded productivity metrics via the Rust agent; sync rollups through the offline-resilient queue.
2. Query and visualize through registry-driven dashboards with live SSE refresh and the MASK switch.
3. Manage alert rules evaluated in the hub **and natively on-device for offline-critical conditions**.
4. Deliver notifications over the shipped SSE/SMTP/toast/webhook rails with dedup and ack lifecycle.
5. Gate everything behind the `ItClearance` space owned by the built-in IT role; ledger every mutation; never exfiltrate raw activity.
