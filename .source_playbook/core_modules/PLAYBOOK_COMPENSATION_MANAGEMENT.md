# Claude Code Playbook: Local-First Compensation & Pay Revision Engine

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Compensation & Pay Revision Engine |
| **Module ID** | `compensation` |
| **Purpose** | CTC structures, multi-currency salary math, revision history, and hike sanction gates. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_COMPENSATION_MANAGEMENT.md` |
| **Frontend** | `src/modules/compensation/` |
| **Native Core** | `src-tauri/src/modules/compensation.rs` |
| **Shared Types** | `src/types/compensation.ts` |
| **Permission Prefix** | `CompClearance::*` |

**Triggers — load this module when:**
- Work involves salary structures, CTC breakdowns, revisions, or appraisal-driven hikes.
- `payroll` needs structural component data, or `performance` outputs feed a hike proposal.

**Dependencies:** `rbac` · `core-hr` · `performance` (appraisal inputs) · feeds `payroll` (export router).

**Rules & Constraints:**
- All financial arithmetic and currency conversion (4-decimal precision) happens in Rust only.
- Revision history is immutable post-commit; hikes stay in `Pending Sanction` until `SANCTION_HIKE` unlocks them.
- Frontend state injection attempts on the sanction gate must raise a terminal security fault.

**Architecture — expected output:**
`TSX salary console` → `IPC firewall gates` → `Rust: propose_salary_revision + sanction_performance_hike + CTC math` → `encrypted SQLite + immutable SalaryRevisionLog + encrypted payroll export`

---

## Role

The Compensation & Pay Revision Engine serves as the secure, local-first platform layer governing dynamic Cost-to-Company (CTC) structural components, multi-currency salary allocations, audit-ready compensation histories, pay revision approvals, and performance-driven hike sanction gates. It acts as the zero-trust gatekeeper for sensitive payroll and financial metadata across desktop, mobile, and web clients.

## Clear Goals

- **Secure Financial Calculations:** Isolate all CTC calculations, salary splits, currency conversions, and adjustments to the native Rust middleware layer, ensuring no client-side mathematical discrepancies.
- **Audit-Ready Ledgers:** Record and protect compensation changes in an append-only, immutable revision history ledger.
- **Appraisal-Hike Lock:** Establish a secure verification sanction gate that holds appraisal hikes in a non-disclosed "Pending Sanction" status until validated by an admin holding appropriate clearance.
- **Secure Cross-Platform Sync:** Ensure offline capability, secure cross-platform synchronisation, and anti-tamper security across Tauri Desktop, Mobile, and Web layouts.

## Constraints

- **Execution Isolation:** All financial arithmetic, currency conversions (with 4-decimal precision), and sanction verification MUST take place solely within the native Rust core.
- **Immutable Log State:** Compensation logs and revision histories are immutable post-commit. Deletions or updates to committed salary histories must be strictly rejected.
- **Sanction Lock:** Hike entries must remain hidden from employees and inactive for payroll processing until `CompClearance::SANCTION_HIKE` clears them.
- **IPC Access Security:** All client queries must traverse the native IPC firewall to prevent IDOR and state injections. Any bypass attempt must trigger a terminal security fault.

## Success Criteria

- Proposing and sanctioning revisions executes error-free, matching exact CTC split equations.
- Unsanctioned hike projections are verified to be invisible to non-administrative profiles.
- Any simulated client-side injection bypass attempt produces a terminal security fault and logs an alert.
- Export processes successfully generate encrypted payroll packages verified against core financial structures.
- Sync state across desktop, web, and mobile converges cleanly without data loss.

## Task

### Task 1: Micro-Component A - Salary Structure Matrix Configuration
- **Action:** Construct a structured Rust schema for compensation components (`SalaryStructure`) featuring explicit parameters for localized currencies, basic pay arrays, allowances (HRA, transport), perks, and benefit deductions.
- **Action:** Implement a strict calculation method in Rust that breaks down a gross annual CTC into precise monthly breakdowns, ensuring fixed vs. variable components sum up cleanly.
- **Verification:** Confirm that currency multi-allocations handle dynamic conversion calculations up to 4 decimal places without rounding mismatches inside the core thread.

### Task 2: Micro-Component B - Pay Revision Lifecycle Middleware
- **Action:** Program a historical ledger data structure (`SalaryRevisionLog`) that logs specific change contexts (`Promotion`, `MarketCorrection`, `AppraisalCycle`), effective start timestamps, and administrative remarks.
- **Action:** Build an execution command named `propose_salary_revision` restricted strictly to users matching the `PROPOSE_REVISION` bitmask.
- **Action:** Prevent historical record sets from being modified or overwritten post-commit, ensuring an audit-ready timeline tracking architecture.

### Task 3: Micro-Component C - Hike Push Sanction Gate Interceptor
- **Action:** Implement a stateful validation bridge linking performance appraisal outputs with active compensation rows.
- **Action:** Program a command lock named `sanction_performance_hike` that holds prospective salary increases in a "Pending Sanction" state, keeping them hidden from employee self-service tabs until explicitly unlocked by an admin holding the `SANCTION_HIKE` token.
- **Verification:** Assert that any attempt to bypass the sanction gate via frontend state injection generates an automatic terminal security fault in the native core.

### Task 4: Micro-Component D - Secure Export Router & Presentation View (TSX)
- **Action:** Build a clean data console grid in the TSX layout layer featuring an isolated personal earnings breakdown page for standard profiles and a master salary calibration workspace for administrators.
- **Action:** Write a secure batch export processor in Rust that packages localized employee structural payroll changes into encrypted payloads for external data ingestion.
- **Action:** Establish complete type-sync safety across the IPC transport layer using automated binding bridges, ensuring frontend data mutations remain strictly bounded by core financial checks.

## Steps

1. **Type Mapping & Schema Initialization:**
   - Define structural types in Rust (`src-tauri/src/modules/compensation.rs`) and sync them to TypeScript (`src/types/compensation.ts`).
   - Run SQLite migrations to setup tables for `salary_structures`, `salary_revision_logs`, and `pending_hikes`.
2. **Core Math Implementation:**
   - Build high-precision CTC parsing logic and currency-conversion utilities in the Rust core.
   - Enforce 4-decimal precision on all numeric transactions.
3. **Firewall and IPC Command Hooks:**
   - Configure IPC handlers for `propose_salary_revision` and `sanction_performance_hike`.
   - Implement bitmask clearance checks matching `CompClearance` within the IPC bridge router.
4. **Hike Lock Integration:**
   - Attach performance appraisal module listeners to catch new appraisal logs and insert them as "Pending Sanction" records.
   - Guard self-service salary queries to filter out any record in a "Pending Sanction" state.
5. **Frontend View Assembly:**
   - Implement UI modules in `src/modules/compensation/` for salary breakdown inspection and hike approval workflows.
   - Integrate custom design tokens to maintain layout alignment.
6. **Testing and Verification:**
   - Draft unit tests checking fixed-variable CTC additions, appraisal-to-hike transformations, and validation bypass scenarios.

## Rules

- **Arithmetic Residency:** All financial math, conversions, and CTC allocations must execute inside native Rust module namespaces.
- **Strict Immutability:** Salary logs are write-once, read-many. Do not implement update or delete endpoints for active revision history.
- **Role Permissions (Bitmask Validation):** All client actions must be authorized against the following permission bits:
  * `CompClearance::VIEW_SALARY_BREAKUP = 0b00000001` (Base employee self-service capability to read personal earnings and download revision letters)
  * `CompClearance::PROPOSE_REVISION    = 0b00000002` (Line manager capability to pitch a structural salary increase or bonus modifier)
  * `CompClearance::SANCTION_HIKE       = 0b00000004` (Compensation Administrator authority to execute appraisal hike push events into active pay scales)
  * `CompClearance::EXPORT_PAYROLL_DATA = 0b00001000` (Exclusive administrative token to batch-export salary structural states to external payroll ledger processors)
- **IDOR Safeguards:** Users querying details must only receive their own records unless they possess managerial or administrative roles.

## Information

Compensation data represents the most highly sensitive financial dataset within the enterprise HR Operating System. Because client-side components within a desktop webview, mobile runtime, or website DOM can be targeted for state manipulation, the Compensation & Pay Revision Engine splits concerns strictly.

### Conceptual Architecture Flow

```
[ .TSX COMPENSATION PORTAL ]           [ ENCRYPTED IPC BRIDGE ]             [ NATIVE FINANCIAL MIDDLEWARE ]

+------------------------------------+                                      +------------------------------------+
| Salary Breakdown & Revisions UI    |                                      | Compensation Control Middleware    |
|                                    |     Dispatches Salary Payloads       |                                    |
| - Component Breakdowns View        | ==================================>  | 1. Enforces Field-Level Isolation  |
| - Hike Push Sanction Gate Boards   |                                      | 2. Computes Fixed vs Variable Math |
| - Revision History Logs Grid       |                                      | 3. Generates Signed Pay Scale Keys |
+------------------------------------+                                      +------------------------------------+
```

The system preserves strict auditing parameters by grouping performance achievements with pay scales, ensuring salary growth remains evidence-based and tamper-resistant.

## Output

1. **Native Module (`src-tauri/src/modules/compensation.rs`):** Holds the logic for calculating salary splits, verification of revision schemas, and sanction locks.
2. **Frontend UI (`src/modules/compensation/`):** React 19 pages displaying clear CTC breakdowns, administrative salary tables, and hike authorization controls.
3. **Database Schemas (`salary_structures`, `salary_revision_logs`, `pending_hikes`):** Secure local tables containing encrypted salary components and cryptographically chained logs.
4. **Data Contract bindings (`src/types/compensation.ts`):** Generated IPC types confirming alignment between client calls and native structures.

## Backend, Frontend Sync Live Desktop, Mobile and Web

To guarantee a reliable, secure local-first user experience across Desktop, Mobile, and Web, the Compensation Engine executes a robust sync posture:

### 1. Local Storage and Offline Queueing
- **Tauri Desktop & Mobile:** Stores active compensation plans and logs locally using an encrypted `rusqlite` database instance.
- **Web App:** Caches structural salary schemas locally using encrypted IndexedDB.
- **Offline Operations:** Managers can draft and submit pay revision proposals while offline. These actions are queued inside an append-only offline action log (`rusqlite` or IndexedDB). Each proposal is hashed and cryptographically signed with the user's private key before being added to the local queue.

### 2. Synchronization Protocol and Bearer Auth
- Upon detecting network reconnection, the client flushes its offline queue to the Sync Hub API via HTTPS POST.
- The sync requests must be authenticated using short-lived JWT bearer tokens containing current bitmask claims (`CompClearance`).
- Retries utilize exponential backoff to handle unstable network environments gracefully.

### 3. Conflict Resolution
- Since salary history is append-only (`SalaryRevisionLog`), revisions are naturally ordered and tracked by sequence version numbers and cryptographic signatures.
- If two managers submit concurrent revisions for the same employee, conflicts are resolved based on:
  - **Sequential Versions:** Transactions are rejected if they apply to an outdated base scale version.
  - **Admin Hierarchy Overrides:** Revisions proposed by higher clearance levels or verified via explicit admin sanctions take priority.
  - **User Resolution:** Any conflicting change triggers an administrative review alert on the Hub for manual calibration.

### 4. G1-G7 Firewall Validation Gates
Every sync or IPC transaction crosses a layered security firewall:
- **G1 (Rate Limiting & Connection Pooling):** Protects endpoints from credential stuffing and API abuse.
- **G2 (Session & Bearer Token Gate):** Verifies the active JWT token and key signature.
- **G3 (Replay Attack Filter):** Checks the transaction nonce and timestamp validity (max skew of 120 seconds).
- **G4 (Schema Sanitization):** Prevents injection attacks and ensures numerical boundaries (e.g. CTC basic components must sum to 100%).
- **G5 (Bitmask Authorization & IDOR Check):** Asserts the client's `CompClearance` permissions and validates that standard profiles can only fetch their own salary rows.
- **G6 (PII Encryption & Field Isolation):** Encrypts salary numeric amounts at rest and separates personal identifiers from raw figures.
- **G7 (Immutable Audit Log):** Appends a hash-chained trace of the revision request to the persistent ledger.

### 5. SSE Channels and Connection Pools
- Active clients maintain Server-Sent Events (SSE) connections with the Hub to receive real-time notifications about approved salary revisions or updated CTC blueprints.
- Network connections are pooled efficiently to prevent port exhaustion.
- If the SSE connection drops, the client automatically falls back to conditional HTTP GET polling with `If-Modified-Since` headers to limit server overhead.