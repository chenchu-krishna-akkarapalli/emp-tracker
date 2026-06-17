# Claude Code Playbook: Local-First HR Analytics & Intelligence Engine

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | HR Analytics & Intelligence |
| **Module ID** | `analytics` |
| **Purpose** | Local analytical compiler — retention risk, diversity distributions, custom reports, compliance parsing without PII leakage. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_HR_ANALYTICS.md` |
| **Frontend** | `src/modules/analytics/` |
| **Native Core** | `src-tauri/src/modules/analytics.rs` |
| **Shared Types** | `src/types/analytics.ts` |
| **Permission Prefix** | `AnalyticsClearance::*` |

## Role
The HR Analytics & Intelligence module (`analytics`) operates as the system's local analytical compiler and deterministic math engine. Working alongside the RBAC system, it compiles workforce metrics—such as attrition rates, diversity distributions, custom report queries, and compliance reports—without exposing raw PII. By executing complex metrics and filters in the native Rust Core layer, it prevents the frontend presentation layer from directly querying sensitive databases.

## Clear Goals
- Build privacy-preserving workforce intelligence dashboards, KPI cards, trend charts, and custom report builders.
- Calculate real-time retention risk scores, headcount trajectories, and diversity distributions securely without PII leakage.
- Ensure optimal, latency-free rendering across Desktop, Mobile, and Web surfaces.
- Abstract database details from presentation layers through a parameterized, read-only native querying interface.

## Constraints
- **Read-Only Operation:** The analytics engine is read-only by design and must never write or mutate primary transaction tables.
- **Anonymity Floor:** A strict minimum cohort floor of 5 individuals is required. Any request or metric aggregation that results in a cohort size smaller than 5 must return a structural refusal, not an empty or partially populated set (same rule as `engagement`).
- **No Direct SQL from UI:** Parameterized query parameters only; raw SQL strings from the frontend are strictly prohibited.
- **Native Calculation:** All aggregation, filter parsing, and calculations must run deterministically in the Rust core. The UI is responsible strictly for rendering the processed results.
- **AEGIS Firewall Constraints:** All operations must pass validation gates:
  - Dashboard viewing requires `AnalyticsClearance::VIEW_DASHBOARDS` (G5 firewall gate).
  - Building custom reports requires `AnalyticsClearance::BUILD_REPORTS` (G5 firewall gate).
  - Exporting raw/un-hashed data requires `AnalyticsClearance::EXPORT_RAW_DATA` (G5 firewall gate) with a cohort minimum of 5, recorded in the G7 audit ledger.
  - De-identified audit tracing requires `AnalyticsClearance::ANONYMIZE_BYPASS` (G5 firewall gate).

## Success Criteria
- **Aggregation Rebuildability:** Deleting the local derived `MetricSnapshot` tables and running the compaction compiler reproduces identical aggregates (rebuildability check).
- **Anonymity Refusals:** Queries attempting to fetch details or filter outputs for cohorts smaller than 5 return a structured refusal code.
- **Decimal Precision:** Retention risk scores and diversity metrics output deterministic results to exactly 4 decimal places on identical snapshots.
- **Type Safety:** The TSX UI component props and the Rust query handlers are compile-time synchronized and type-safe across the Tauri IPC transport layer.
- **Export Control & Security:** Any raw data export checks for `EXPORT_RAW_DATA`, writes a G7 audit log record (`actor_id`, `scope`, `row_count`, `timestamp`), and encrypts the exported payloads at rest.

## Task
- **Micro-Component A - Derived Aggregation Store:** Define the Rust schema for derived metric snapshots and schedule local background compaction loops.
- **Micro-Component B - Parameterized Query Compiler:** Program the native query handler that converts grammar filters into parameterized SQL and enforces cohort privacy boundaries.
- **Micro-Component C - Retention Risk & Diversity Metric Engines:** Implement native calculators for attrition rates, diversity distributions, and composite retention risk.
- **Micro-Component D - Export Governor & TSX Intelligence Grid:** Code the React 19 dashboard components, drag-and-drop report layout, and the audited, encrypted export functions.

## Steps
1. **Define Schema:** Write the Rust struct representing `MetricSnapshot` tracking metric keys (`Headcount`, `Attrition`, `AbsenceRate`, `CostPerHire`), period stamps, and dimension hashes (`Department`, `Location`, `Grade`).
2. **Setup Compaction Loop:** Code a background service that queries the source data modules (`core-hr`, `attendance`, `leave`, `payroll`, `engagement`, `ai-monitoring`) and populates the local derived store on schedule.
3. **Register Tauri Command:** Implement `execute_analytics_query` in `src-tauri/src/modules/analytics.rs` using typed parameters for metrics, dimensions, period, and filter scopes.
4. **Implement Cohort Validation:** In the query execution engine, count the subject size of groups before returning data; fail with a refusal error if any group size is `< 5`.
5. **Develop Metric Calculators:** Write algorithms in Rust that calculate retention risk based on tenure, compa-ratio, engagement variance, and absence rates, outputting a bounded score.
6. **Build Diversity Calculators:** Implement code to calculate diversity metrics that only expose percentages/proportions rather than absolute lists of protected attributes.
7. **Construct UI Views:** Implement TSX dashboards with React 19 and Tailwind 4 matching the design tokens in `.source_playbook/Design/DESIGN_SYSTEM.md`.
8. **Secure Exporter:** Code the command checking `EXPORT_RAW_DATA`, writing `actor_id`, `scope`, `row_count`, and `timestamp` to the ledger, and encrypting the payload.
9. **Verify System Flow:** Delete the derived tables, trigger compaction, and confirm that the generated charts represent identical data metrics.

## Rules
- **Security Access Control Bitmasks:** Enforce:
  * `AnalyticsClearance::VIEW_DASHBOARDS = 0b00000001` (Base supervisor access to view team aggregate metrics)
  * `AnalyticsClearance::BUILD_REPORTS    = 0b00000010` (Manager privilege to build custom tabular queries and metrics filters)
  * `AnalyticsClearance::EXPORT_RAW_DATA   = 0b00000100` (Administrative capacity to dump un-hashed data vectors to external payloads)
  * `AnalyticsClearance::ANONYMIZE_BYPASS  = 0b00001000` (Executive authorization to run audit tracing onto de-identified data tracks)
- **PII Leak Prevention:** Protected raw attributes must never be returned. Distribution engines must normalize and bucket aggregates.
- **Auditing Enforcement:** Any data extraction or bypass of anonymity controls requires logging to an immutable, cryptographically chained, append-only audit ledger.
- **Access Verification:** All commands must pass verification against the user's bitmask clearance before accessing data.

## Information

### Triggers & Dependencies
- **Triggers:** Load this module when:
  - Building dashboards, KPI cards, trend charts, or the custom report builder.
  - Any module needs aggregate intelligence (attrition, headcount, diversity, cost curves).
- **Dependencies:** `rbac` · read-only access to every data module (`core-hr`, `attendance`, `leave`, `payroll`, `engagement`, `ai-monitoring`, …).

### Architectural Data Flow Diagram
```
[ .TSX INTELLIGENCE GRID ]             [ QUERY TRANSPORT BRIDGE ]            [ NATIVE ANALYTICAL COMPILER ]

+------------------------------------+                                      +------------------------------------+
| Workforce Intelligence Dashboards  |                                      | Deterministic Metric Middleware    |
|                                    |    Parameterized Query Payload       |                                    |
| - KPI Cards & Trend Visualizations | ==================================>  | 1. Validates Query Grammar & Scope |
| - Custom Report Builder Canvas     |                                      | 2. Enforces Cohort Anonymity Floor |
| - Compliance Export Workspaces     |                                      | 3. Compiles Aggregates from Store  |
+------------------------------------+                                      +------------------------------------+
```

### Integrated Micro-Components Map
- **Micro-Component A: Aggregation Store:** Builds derived, rebuildable local time-series tables (`MetricSnapshot`).
- **Micro-Component B: Query Compiler:** Parses parameterized report grammars into safe, read-only SQL plans against the derived cache.
- **Micro-Component C: Metric Engines:** Computes retention risk indices, diversity ratios, and attrition trends in native Rust.
- **Micro-Component D: Export Governor:** Validates `EXPORT_RAW_DATA` permissions, formats encrypted payloads, and writes G7 audit log entries.

## Output
- **Tauri Native Handler:** `src-tauri/src/modules/analytics.rs` housing parameterized query compilation and metric calculation code.
- **TSX Dashboard & Report Builder:** UI elements in `src/modules/analytics/` providing layouts for custom reports and metrics widgets.
- **Shared Types Definitions:** TypeScript structures in `src/types/analytics.ts` representing query configurations and payload metrics.
- **G7 Audit Ledger Records:** Cryptographically signed, immutable logs verifying all raw exports and de-anonymization actions.

## Backend, Frontend Sync Live Desktop, Mobile and Web

### 1. Desktop Synchronization Architecture (Tauri + Local SQLite)
- **Local SQLite Cache:** Tauri clients utilize `rusqlite` to store a local instance of the derived `MetricSnapshot` tables. Dashboards query this local database for instantaneous rendering.
- **Offline Operations:** When offline, calculations and queries continue to be resolved locally. Custom report builder configurations are stored locally in the sync queue.
- **Sync Handshake:** When online status is established, local changes (like custom report configurations) are pushed to the Sync Hub via a connection pool using Bearer Token authentication. The request is intercepted and verified by the AEGIS G1-G7 firewall validation gates.
- **Recompilation Trigger:** If source data tables (like attendance logs) synchronize, the local client triggers an asynchronous compaction loop in Rust to rebuild the local time-series store.

### 2. Mobile Synchronization Architecture (Embedded SQLite + Sync Queue)
- **Local DB Mirror:** Mobile clients run an embedded SQLite database matching the Desktop schema.
- **Queued Operations:** Actions (such as updating filter criteria, export requests, or customized KPIs) are appended to a persistent local sync queue.
- **Sync Transport:** The mobile app synchronizes with the Sync Hub using HTTPS POST endpoints and Bearer Token authentication. Background workers process the queue when cellular or Wi-Fi connectivity is restored.
- **Anonymity Safeguards:** Mobile metrics are compiled locally to protect employee PII. No raw employee tables are synced to the mobile client; only pre-aggregated, de-identified snapshots.

### 3. Web Synchronization Architecture (Direct Hub + SSE Channels)
- **No Client DB:** The web frontend (React 19) does not maintain a local database. All dashboards and custom report widgets fetch data directly from the server-side Sync Hub.
- **Real-Time Delivery:** Live analytics updates are streamed to the web client via Server-Sent Events (SSE) channels linked to Axum network connection pools.
- **Centralized Execution:** The Axum hub acts as the compiler. It parses parameterized query grammars, validates the request against the client's `rbac` credentials using G1-G7 firewall validation gates, verifies cohort floors, and queries the primary database.

### 4. Conflict Resolution & Derived Store Posture
- **Derived Cache Strategy:** Because `analytics` is a derived store compiled from source records, conflict resolution is simplified. It delegates data merge conflicts to system-of-record modules (`core-hr`, `attendance`, `leave`).
- **Invalidation & Re-compilation:** When source records are updated (with conflicts resolved using Last-Write-Wins or Vector Clocks), the Sync Hub pushes invalidation signals to connected clients.
- **Compaction Execution:** Upon receiving an invalidation signal, the desktop, web, or mobile analytics compiler triggers a background compaction, re-compiling the derived store from scratch. This guarantees consistency across all platforms without complex delta merges in the analytical layer.
