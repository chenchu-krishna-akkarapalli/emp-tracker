# New Features List — Futuristic Competitive Roadmap (Employee Tracker AIOS)

> **What this file is.** The feature charter for beating the products giant and small
> companies currently tolerate — and exactly how the Rust core makes each feature possible.
> Companion specs: [.source_playbook/system-metrics/module-1.md](.source_playbook/system-metrics/module-1.md)
> (functional) and [module-2.md](.source_playbook/system-metrics/module-2.md) (non-functional)
> for the monitoring slice. Every feature lands behind the AEGIS gates with bitmask clearance
> and the append-only audit ledger — no exceptions, per the prime directives in `claude.md`.

---

## 0. Competitive Frame

| Arena | Incumbents | The weakness we exploit |
|---|---|---|
| HR suite | Zoho People, Workday, BambooHR, Keka, Darwinbox | Cloud-only, per-seat pricing, weak offline story, PII scattered across SaaS regions |
| Productivity monitoring | Hubstaff, Time Doctor, ActivTrak, Teramind | Surveillance-ware: screenshots/keystrokes shipped to a vendor cloud; heavy Electron/.NET agents; employee distrust kills adoption |
| IT fleet / endpoint mgmt | Datadog, NinjaOne, Atera, Intune | Per-endpoint pricing that punishes scale, internet-dependent, overkill below ~5K seats |
| Alerting / on-call | PagerDuty, Opsgenie | Per-user pricing small companies skip entirely; HR signals and IT signals never converge in one system |

**Our unfair advantages (the Rust dividend):**

1. **One native agent, no Electron** — the Tauri desktop core doubles as the telemetry agent: target < 30 MB RSS, < 1% CPU, single signed binary.
2. **Local-first, hybrid sync** — works in air-gapped plants and field offices; queues in SQLite, reconciles with the Docker hub when online (hub is source of record).
3. **Privacy as a moat, not a checkbox** — raw activity never leaves the workstation; only aggregates sync. Incumbent monitoring tools cannot copy this without rewriting their architecture.
4. **Compliance evidence is free** — every mutation is already hash-chained in the AEGIS G7 ledger; audit exports are a query, not a project.
5. **Self-hosted economics** — the entire stack (hub + Postgres + nginx) runs on one VPS via `docker compose`. Zero per-seat tax.

---

## 1. Problems → Features Map

| Who hurts | The problem today | Our feature |
|---|---|---|
| Giant cos | Insider-risk tools are creepy and legally radioactive | F4 privacy-bounded security signals (on-device scoring, purpose-logged drill-down) |
| Giant cos | Audit/SOC2 evidence collection is a quarterly fire drill | F8 hash-chained evidence bundles |
| Giant cos | Endpoint agents (Java/.NET/Electron) eat 5–15% CPU fleet-wide | F10 Rust agent footprint budget |
| Small cos | Can't afford Datadog + Hubstaff + PagerDuty + Zoho stacked | F2+F3 converged fleet/alerting inside the HR system they already run |
| Small cos | No IT staff — nobody notices a dying disk until payroll day | F2 predictive device-health alerts |
| Both | Productivity tools measure keystrokes, not outcomes — and employees revolt | F1 category-level focus analytics + employee transparency mirror |
| Both | Time theft / clock fraud | Already shipped: monotonic BootClock anti-tamper punches; F5 extends with drift attestation |
| Both | Burnout invisible until resignation | F6 wellbeing early-warning (cohort-anonymized) |

---

## 2. Feature Clusters

### F1 — Workforce Productivity Intelligence (flagship · IT Role Component)
Category-level activity analytics computed **on-device** in Rust; only 5-minute rollups and scores ever sync.

- Foreground-app sampling via `windows` crate (`GetForegroundWindow` + process exe → category dictionary). **Window titles, URLs, and keystrokes are never collected** — exe-to-category mapping only.
- Idle/away detection via `GetLastInputInfo`; focus blocks = ≥25 continuous minutes in a productive category.
- Productivity pulse score computed locally (Rust scoring fn, deterministic, auditable) — raw event stream stays in an on-device SQLite ring buffer (7 days) and is purged.
- **Transparency mirror:** every employee sees exactly what synced about them, in their ESS view — the anti-Teramind position.
- Aggregate reports enforce the cohort ≥ 5 anonymity floor (prime directive #2).
- *Rust leverage:* `sysinfo`, `windows`, `rusqlite` ring buffer, zero-copy sampling loop on a `tokio` interval.
- *Beats:* ActivTrak/Teramind on trust, agent weight, and data-residency; Zoho on having native telemetry at all.

### F2 — IT Fleet Command (IT Role Component)
The IT admin's cockpit: every workstation's health, posture, and inventory — self-hosted.

- Health: CPU/mem/disk/network via `sysinfo`; disk SMART + battery wear via WMI (`windows` crate).
- Security posture: AV/firewall state (SecurityCenter2 WMI), patch level (QuickFixEngineering), BitLocker status, USB mass-storage attach events.
- Software inventory + license seat audit from registry uninstall keys — flag shadow IT and unused paid seats.
- Predictive failure: EWMA trend on SMART reallocated sectors + disk-fill forecast ("EMP-0042's disk full in ~9 days").
- Remote diagnostics: Ed25519-signed command channel (collect diagnostic bundle, restart agent) — every command audit-logged **and** surfaced to the employee as a desktop toast (transparency again).
- *Rust leverage:* `windows`/WMI, `ed25519-dalek` signed envelopes, the existing reqwest sync pipeline.
- *Beats:* NinjaOne/Atera pricing; Intune complexity for SMBs.

### F3 — Real-Time Alerting & Anomaly Engine
PagerDuty-lite fused into the HR/IT system (spec: system-metrics module-1 §3–4, module-2 §3).

- Rule engine in the hub (`tokio` evaluation tick ≤ 15 s): thresholds, duration windows, rate-of-change, EWMA/z-score anomaly baselines.
- **Offline-native rules:** the Rust agent evaluates critical local rules (disk > 95%, CPU pegged) every sample and fires a desktop toast even with no network — incumbents cannot alert an offline endpoint.
- Storm suppression: dedupe key + cooldown + maintenance windows.
- Delivery reuses shipped rails: SSE NotificationBell, SMTP mailer, `tauri-plugin-notification` toasts, HMAC-signed webhooks.
- *Beats:* PagerDuty on price (free), Datadog monitors on setup time.

### F4 — Privacy-Bounded Insider-Risk Signals
Security signals without the surveillance lawsuit.

- Signals: USB exfil-volume spikes, off-hours access pattern shifts, impossible-travel between desktop workstation_tag and web sessions, mass-export attempts (egress gate already counts).
- Scored on-device / in-hub as **risk events, not activity logs** — reviewer sees the signal, not the employee's screen.
- Per-employee drill-down requires elevated clearance **and writes a purpose-logged ledger entry** — reviewing is itself reviewed.
- *Beats:* Teramind/DLP suites on legal defensibility (GDPR/DPDP-compatible by construction).

### F5 — Trust & Anti-Fraud Hardening
Extends the shipped monotonic BootClock anti-tamper line.

- NTP drift attestation: agent reports wall-vs-monotonic skew; hub flags clock manipulation fleet-wide.
- TPM-backed workstation identity (Windows attestation APIs) upgrading the current `workstation_tag`.
- Windows Hello / passkey login (`windows` WebAuthn APIs) — replaces the P1 password factor with phishing-proof auth.
- Signed telemetry envelopes end-to-end (`ed25519-dalek`), mirroring punch `device_sig`.

### F6 — Wellbeing & Burnout Early-Warning
The HR-side payoff of F1 data — strictly cohort-anonymized (≥ 5).

- Overtime trend + focus/meeting imbalance + late-night activity drift → team-level burnout index for HR.
- Local break nudges: desktop toast after N hours unbroken focus — computed and kept **on-device only**, never reported.
- Correlates with shipped leave/attendance data for an attrition-risk panel (Analytics playbook grammar).

### F7 — Offline-First Resilience, Finished
- Conflict-free queue reconciliation (event-time LWW now; CRDT via `automerge` for org docs later).
- 30-day offline operation budget with ring-buffer eviction (health metrics drop first; punches never drop).
- Delta sync + zstd compression on batch envelopes.

### F8 — Compliance & Evidence Factory
- One-click evidence bundle: time-boxed zip of ledger slices + SHA-256 manifest (the `archives/` pattern, productized).
- Retention policies per data class; right-to-erasure via key destruction + ledger tombstones (PII fields are encrypted, so destroying the key is erasure — ledger chain stays intact).
- SOC2/ISO helper reports generated from the ledger.

### F9 — Live Ops Canvas
- SSE-driven live dashboard tiles (fleet heatmap, alert feed, who's-online presence) in the Intelligence group.
- Respects the global MASK switch — demo/screen-share safe by default.
- Tray HUD (PLAYBOOK_SYSTEM_MONITORING) showing agent state + today's focus score.

### F10 — Footprint as a Feature (the Rust flex)
Published, CI-enforced budgets — marketing numbers competitors can't print:

| Budget | Target |
|---|---|
| Agent RSS | < 30 MB |
| Agent CPU (avg / sampling peak) | < 1% / < 3% |
| Agent binary | < 12 MB, single file |
| Bandwidth per agent | < 2 MB/day |
| Hub for 50 employees | one $5 VPS |

### F11 — Moonshots (P2+)
- **Local AI copilot:** quantized small model via `candle`/ONNX answering "show leave clashes next sprint" — natural language compiled to the typed read-only analytics grammar; zero PII egress.
- Org-wide knowledge CRDT sync (`automerge-rs`) for policies/handbooks with e-sign (Documents playbook).
- WASM plugin sandbox so customers ship custom gates/metrics without forking the core.

---

## 3. Phasing

| Phase | Scope | Artifacts |
|---|---|---|
| **P0 (next build)** | F1 + F2 core sampling, ingestion, fleet dashboard, IT role | SQLite v9, `08_system_metrics.sql`, `ItClearance` space, `system_metrics.rs`, hub `/v1/metrics/*` — see module-1 §Integration Contract |
| **P1** | F3 full rule engine + F5 attestation + F9 live canvas | alert tables, SSE tiles, Windows Hello |
| **P2** | F4, F6, F8 productization, F7 CRDT | risk scoring, evidence factory |
| **P3** | F11 moonshots | candle copilot, WASM plugins |

## 4. KPIs to Beat

| KPI | Us (target) | Typical incumbent |
|---|---|---|
| Alert latency (online) | < 60 s | 1–5 min |
| Alert capability (offline endpoint) | native toast, queued | none |
| Agent overhead | < 1% CPU / 30 MB | 3–10% / 150–400 MB |
| Raw activity data leaving device | none (rollups only) | full streams/screenshots |
| Cost at 50 seats | self-hosted ≈ $5/mo | $400–900/mo stacked SaaS |
| Audit evidence prep | minutes (ledger query) | days |

---

*Maintenance: when a feature ships, move its row into the module registry / MASTER_INDEX and strike it here. This file is a charter, not a status board.*
