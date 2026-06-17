# Claude Code Playbook: Local-First Objectives & Key Results (OKR) Engine

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | OKR Goal Management Engine |
| **Module ID** | `okr` |
| **Purpose** | Multi-tier objective trees (Org→Individual), weighted progress rollups, and RAG deviation alerts. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_OKR_MANAGEMENT.md` |
| **Frontend** | `src/modules/okr/` |
| **Native Core** | `src-tauri/src/modules/okr.rs` |
| **Shared Types** | `src/types/okr.ts` |
| **Permission Prefix** | `OkrClearance::*` |

**Triggers — load this module when:**
- Building objective hierarchies, KR check-ins, cascade math, or quarter-cycle administration.
- `performance` links appraisal goals to strategic objectives.

**Dependencies:** `rbac` · `core-hr` (org tiers) · pairs with `performance`.

**Rules & Constraints:**
- Cascading rollups and weight blending compute in Rust to multi-decimal precision.
- Check-ins on expired quarters are rejected; >15% progress slip auto-flags `At Risk`/`Needs Attention`.
- Alignment edits require `ALIGN_OBJECTIVE`; cycle configuration requires `MODULE_ADMIN`.

**Architecture — expected output:**
`TSX goal tree explorer + RAG alerts` → `IPC firewall gates` → `Rust: register_kr_checkin + cascade calculator + deviation watcher` → `encrypted SQLite OKR timeline ledger`

---

## Role
This module is owned by the Senior Full stack Developers Team @.source_playbook/core_modules, operating as platform architects and automation specialists to maintain a robust, local-first, zero-trust HR Operating System (Tauri 2 + React 19 + TypeScript + Tailwind CSS 4) with backend-driven safety. For the OKR Goal Management Engine (`okr`), the role focuses on designing secure, multi-tier objective mapping, progress calculations, and alert mechanisms that enforce a local-first paradigm with backend validation.

## Clear Goals
Build a multi-tiered objective hierarchy tracking system (Organization $\rightarrow$ Location $\rightarrow$ Department $\rightarrow$ Team $\rightarrow$ Individual) that calculates key result and sub-key result progress using dynamic weights.
Track progress check-ins with cryptographic signatures, calculate cascading tree-node rollups, and generate automated real-time status alerts (RAG deviation tracking) to indicate when goals fall behind schedule.

## Constraints
1. **Zero-Trust Calculations:** All progress weight calculations, hierarchical rollups, and status updates must be computed in the Rust Core layer, not in the frontend/webview memory.
2. **Cycle Deadlines:** Check-ins on expired quarters or cycles must be rejected.
3. **Progress Slip Validation:** Progress deviations exceeding 15% behind the target schedule must automatically trigger a status flag change to `Needs Attention` or `At Risk`.
4. **Access Control:** Any alignment edits require the `ALIGN_OBJECTIVE` permission; configuration of cycle parameters requires the `MODULE_ADMIN` permission. Access checks must use the `OkrClearance::*` bitmask clearance system.
5. **Data Protection:** No PII or strategic performance indicators are stored raw/unencrypted locally. All transactions must pass the AEGIS firewall gates.

## Success Criteria
- Hierarchical objective cascades calculate accurately to multi-decimal float precision without truncation errors.
- Real-time RAG warnings trigger instantly when actual progress slips more than 15% behind target progress schedules.
- System handles multi-surface offline queueing and synchronization correctly, ensuring offline actions are stored locally in rusqlite, queued, and successfully resolved during sync.
- Clearance validation successfully verifies permissions at the IPC layer using the bitmask: `VIEW_STRATEGY`, `SUBMIT_CHECKIN`, `ALIGN_OBJECTIVE`, `MODULE_ADMIN`.

## Task
- **Task 1: Micro-Component A - Multi-Tier Hierarchy Registry & Mapping**
  - **Action:** Construct a structured Rust schema for objectives (`ObjectiveNode`) containing cycle identifiers, structural tiers (`Organization`, `Location`, `Department`, `Individual`), and optional parent objective keys.
  - **Action:** Build a structural schema for key outcomes (`KeyResultNode`) and sub-components (`SubKeyResultNode`) carrying parameter types for metric rules (`Numerical`, `Percentage`, `Boolean`), initialization states, and target milestones.
  - **Action:** Map work-location identifiers to specific objective rows, restricting administrative creation steps to users holding the appropriate location-admin credentials.
- **Task 2: Micro-Component B - Mathematical Progress & Weightage Calculator**
  - **Action:** Implement an aggregation rule inside the Rust native layer to automatically calculate parent objective states by blending underlying KR and Sub-KR completions based on assigned weight distributions.
  - **Action:** Create a data entry validation command named `register_kr_checkin` to log historical progress milestones while preventing updates to objectives tied to expired quarter timelines.
  - **Verification:** Ensure that quantitative balance tracking algorithms are calculated precisely down to multi-decimal floats inside the core without experiencing structural truncation errors.
- **Task 3: Micro-Component C - Automated Deviation Status Engine (RAG Alerts)**
  - **Action:** Build a monitoring algorithm to check actual goal accomplishments against expected execution targets over standard 3-month quarter intervals.
  - **Action:** Program automatic status assignments based on progress slip margins (e.g., if completion trails expectations by more than 15%, toggle the node state dynamically to `Needs Attention` or `At Risk`).
  - **Action:** Store all OKR timeline states securely within a local encrypted SQLite database table using clear audit logging fields.
- **Task 4: Micro-Component D - Alignment Approvals & Interactive Views (TSX)**
  - **Action:** Build a dynamic tree view in the TSX layout layer to trace strategic goal alignments from high-level corporate objectives down to individual key results.
  - **Action:** Implement an approval workflow wrapper that pauses goal updates and displays a `Pending Admin Approval` block on the frontend if the user profile lacks the necessary clearance tokens.
  - **Action:** Configure complete type-sync safety across the IPC transport layer using automated binding tools, ensuring frontend check-in sliders remain securely constrained by the validation rules defined in the Rust core.

## Steps
1. Define the Rust data models (`ObjectiveNode`, `KeyResultNode`, `SubKeyResultNode`) in the core module, mapping structural tiers and linking objectives to parents.
2. Implement the cascade calculations inside `src-tauri/src/modules/okr.rs` with multi-decimal float accuracy to aggregate weights.
3. Write the validation middleware for `register_kr_checkin` command to prevent updates to expired timelines.
4. Implement the RAG deviation alert algorithm using expected progress calculations over time windows.
5. Create the database tables in SQLite (`okr_timeline`, `objectives`, `key_results`) with column encryption for PII or sensitive metrics.
6. Build the TSX goal-tree UI components with interactive sliders, alignment graphs, and progress indicators.
7. Wrap actions with IPC commands that check bitmask clearances and route requests through firewall gates.
8. Implement the sync queue handler for offline-first check-ins and resolution of sync conflicts.

## Rules
- **Access Check Bitmask Definitions:**
  * `OkrClearance::VIEW_STRATEGY    = 0b00000001` (Base worker ability to browse organization, location, and department-tier OKRs)
  * `OkrClearance::SUBMIT_CHECKIN   = 0b00000002` (Employee capacity to perform quantitative progress check-ins on assigned Key Results)
  * `OkrClearance::ALIGN_OBJECTIVE  = 0b00000004` (Manager permission to create structural alignments linking team targets to upper corporate milestones)
  * `OkrClearance::MODULE_ADMIN     = 0b00001000` (Exclusive OKR Administrator privilege to establish quarterly cycle durations and configure status deviation rules)
- All business calculations (aggregations, RAG checks, weight blending) are strictly run in the Rust native layer.
- Check-ins are rejected if the cycle is locked or expired.
- Any manual alignment edits require the user to hold `OkrClearance::ALIGN_OBJECTIVE`.
- Any cycle configuration requires the user to hold `OkrClearance::MODULE_ADMIN`.

## Information
Strategic OKR goals dictate organization-wide priority vectors and resource allocations. Because the client webview memory layer is inherently exposed to modifications via local dev tools, all mathematical progress weights, hierarchical cascading paths, score calculations, and deviation tracking parameters are computed and verified exclusively within the native Rust Core layer.

### Zoho HRMS OKR Parity & Hybrid Sync Posture
To compete with Zoho's goal and OKR tracking (e.g., multi-tier hierarchies, progress rollups, Key Result check-ins, and automated RAG warnings), the OKR module enforces:
1. **Multi-Surface Goal Check-ins:** Employees can check in Key Results via Mobile, Website, or Desktop. Check-ins are cryptographically signed before sync.
2. **Synchronized Cascade Trees:** The alignment hierarchy (Org $\rightarrow$ Department $\rightarrow$ Team $\rightarrow$ Individual) is resolved at the sync hub. Local clients cache the tree structure in SQLite to support offline read access and progress calculations.
3. **AEGIS Firewall Constraints:** Modifying alignments requires `OkrClearance::ALIGN_OBJECTIVE` (G5), cycle configuration edits require `MODULE_ADMIN` (G5), and all check-in mutations are logged in the G7 audit ledger.

```
[ .TSX OKR INTERFACE ]                 [ NATIVE INTERCONNECT ]               [ SECURE SQLITE DATA LEDGER ]
+------------------------------------+                                      +------------------------------------+
| Dynamic Multi-Tier Goal Explorer   |                                      | OKR Validation Middleware Engine   |
|                                    |    Serial JSON Check-In Payload      |                                    |
| - Individual / Org Toggle Controls | ==================================>  | 1. Enforces Active Cycle Deadlines |
| - Quantitative Sliders & Toggles   |                                      | 2. Re-calculates Cascading Nodes   |
| - Real-Time Status Alerts (RAG)    |                                      | 3. Computes Target Progress Slips  |
+------------------------------------+                                      +------------------------------------+
```

### Integrated Micro-Components Map
The goal tracking system is segmented into four distinct, self-contained system micro-components:
* **Micro-Component A: Hierarchy Registry** — Maps multi-tier tiers (Org, Location, Dept, Individual)
* **Micro-Component B: Progress Calculator** — Aggregates Sub-KRs and KRs into parent Objective values
* **Micro-Component C: Deviation Watcher** — Tracks actual vs expected progress for RAG alerts
* **Micro-Component D: Approval Workflow** — Restricts objective creation and alignments via tokens

## Output
Expected artifacts, files, and outputs:
- **Tauri Commands:**
  - `register_kr_checkin(payload: CheckInPayload) -> Result<OkrSummary, OkrError>`
  - `update_objective_alignment(payload: AlignmentPayload) -> Result<(), OkrError>`
  - `get_okr_tree(cycle_id: String) -> Result<Vec<ObjectiveNode>, OkrError>`
- **Database Tables (SQLite):**
  - `okr_objectives` (id, title, tier, parent_id, weight, progress, status, cycle_id)
  - `okr_key_results` (id, objective_id, target, current, weight, type)
  - `okr_sub_key_results` (id, key_result_id, target, current, weight)
  - `okr_checkins` (id, key_result_id, value, note, timestamp, status, signature, is_synced)
- **Frontend TSX Components:**
  - `OkrTreeExplorer.tsx` - Displays hierarchical cascade graph.
  - `KrCheckInSlider.tsx` - Form/slider for inputting check-in metrics.
  - `RAGStatusBadge.tsx` - RAG warning alert visual.

## Backend, Frontend Sync Live Desktop, Mobile and Web
This section details the synchronization architecture required to keep local-first desktop, mobile, and web targets perfectly aligned with the online hub.

### 1. Offline Queues (rusqlite/SQLite)
- Local mutations (check-ins, new key results, alignments) are written to a local `okr_sync_queue` table in SQLite (`rusqlite`) on the Desktop/Mobile targets.
- Each queue entry contains a UUID, the database operation (INSERT/UPDATE), the payload as JSON, and a cryptographically signed signature created using the client's local private key.
- Mutations are executed optimistically on the local state, triggering real-time UI updates (e.g., local cascade progress computations).
- The web target uses IndexedDB or local memory queues (with fallback to LocalStorage) to store pending sync events when offline.

### 2. Bearer Token Sync & Authentication
- All requests connecting to the central sync hub require an active JSON Web Token (JWT) transmitted via the HTTP `Authorization: Bearer <token>` header.
- Token refresh handles offline-to-online transitions. When the device returns online, the client handshake protocol checks token expiration and performs a silent refresh if necessary prior to flushing the queue.

### 3. Conflict Resolution Strategy
- **Time-Ordering & Immutable Logs:** Check-ins are historically structured as append-only timeline events. The sync hub resolves concurrent check-ins using a last-writer-wins (LWW) policy or mathematical aggregation (blending/summing incremental updates) based on chronological timestamp offsets.
- **Hierarchical Alignments:** If two managers modify the same objective alignment tree concurrently, the hub rejects the outdated alignment state, returns the structural diff, and prompts the client to merge or accept the parent-tier master state.

### 4. G1-G7 Firewall Validation Gates
All transactions arriving at the hub or native Core IPC boundary must pass through the AEGIS firewall validation checkpoints:
- **G1 (Protocol Guard):** Blocks corrupted payload structures, ensuring all incoming sync JSON payloads match the expected strict Rust/TS structural definitions.
- **G2 (Rate Limiter):** Throttles rapid check-in updates or sync requests to prevent denial-of-service conditions (e.g., max 10 sync actions/sec per client).
- **G3 (Identity Sanitizer):** Validates and decrypts user payload identity headers, stripping unauthorized metadata or PII from the logs.
- **G4 (Payload Validator):** Runs type checks and verifies numeric progress values are between 0% and 100% (or match target range metrics).
- **G5 (Clearance Verifier):** Evaluates `OkrClearance::*` bitmasks using the signature token before executing alignments or configurations.
- **G6 (Behavioral Watcher):** Monitors check-in frequency and alerts if automated scripts attempt massive goal modifications.
- **G7 (Immutable Audit Ledger):** Commits every successful OKR update to the cryptographically chained audit log before final DB persist.

### 5. SSE Channels & Network Pools
- **Real-Time Updates:** The sync hub broadcasts changes to connected web and desktop targets using Server-Sent Events (SSE) channels. When an alignment or organizational OKR changes on one surface, the other surfaces receive a live push event to invalidate local caches and re-trigger cascade math.
- **Network Pools:** Tauri clients and Web clients utilize connection pools (`reqwest` in Rust core, keep-alive client-side fetch pools in web) to manage persistent sync channels efficiently, switching down to poll intervals under metered connection configurations.