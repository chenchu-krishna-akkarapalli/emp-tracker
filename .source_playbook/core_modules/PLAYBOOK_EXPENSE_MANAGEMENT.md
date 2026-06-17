# Claude Code Playbook: Local-First Travel & Expense Management Engine

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Travel & Expense Management |
| **Module ID** | `expense` |
| **Purpose** | Trip requests, expense claims, receipt vault, policy-violation interceptor, multi-currency settlements. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_EXPENSE_MANAGEMENT.md` |
| **Frontend** | `src/modules/expense/` |
| **Native Core** | `src-tauri/src/modules/expense.rs` |
| **Shared Types** | `src/types/expense.ts` |
| **Permission Prefix** | `ExpenseClearance::*` |

**Triggers — load this module when:**
- Building claims, receipts, trip approvals, or spending-cap policy logic.
- `payroll` ingests approved reimbursements.

**Dependencies:** `rbac` · `core-hr` · feeds `payroll` (settlement router).

**Rules & Constraints:**
- Policy thresholds, currency conversion (4-decimal), and approval signatures run in Rust only.
- Over-threshold items auto-flag `Policy Violation: Out of Bounds` unless justified AND approver holds `AUDIT_FINANCE`.
- Locked/processed reports reject modification; receipts verified by attachment hash.

**Architecture — expected output:**
`TSX claims workbook + receipt dropzone` → `IPC firewall gates` → `Rust: evaluate_expense_compliance + settlement router` → `encrypted SQLite immutable claim audit trail`

---

## Role
The platform architect and full-stack implementation team for the Travel & Expense Management (`expense`) module. This role is responsible for establishing a local-first, zero-trust travel expense ledger, pre-travel trip registry, dynamic compliance interceptor, and a multi-currency settlement router that synchronizes state securely and conflict-free across Desktop, Mobile, and Web surfaces.

## Clear Goals
- Establish a zero-trust, local-first Travel and Expense Management engine.
- Enforce strict travel policies and compliance verification locally within the native core before synchronization.
- Implement secure receipt metadata validation using file hashing techniques.
- Enable high-fidelity multi-currency conversion processing and multi-stage trip request logging.
- Log all expense state updates, approvals, and settlements in an encrypted local SQLite database with an immutable audit trail.

## Constraints
- Policy thresholds, currency conversion calculations (enforcing 4-decimal precision), and approval signatures must run exclusively in the native Rust core.
- Any expense line exceeding policy thresholds must be intercepted and automatically flagged as `Policy Violation: Out of Bounds` unless accompanied by a justification string and approved by an identity holding the `AUDIT_FINANCE` clearance.
- Locked, closed, or already processed expense reports and reimbursement matrices must reject any modification attempts and return clear error codes.
- Receipt uploads must be verified using local attachment cryptographic hashes before synchronization.
- Direct database writes or compliance calculations from the TSX frontend are strictly prohibited.

## Success Criteria
- Rust structures for trip registry (`TravelTripRecord`, `ArrangementStage`) and expense ledgers (`ExpenseReportNode`, `ExpenseLineItem`) compile cleanly.
- Type synchronization scripts map TS interfaces (`src/types/expense.ts`) to mirror the Rust structs and bitmask permissions exactly.
- Native command `evaluate_expense_compliance` blocks policy bypasses and prevents decimal rounding drift during database queries.
- UI workbook forms, receipt dropzones, and reviewer grids reflect permission bitmasks dynamically.
- Synchronization across Desktop, Mobile, and Web surfaces successfully handles offline claim entries and queue synchronization.
- Encrypted SQLite ledger enforces immutable logs containing timestamps, approver IDs, original amounts, and approved amounts, failing validation if tampered.

## Task
- **Task 1: Pre-Travel Trip Request Registry (Micro-Component A)**
  Define trip models, workflow stages, and trip-dependency validation bounds.
- **Task 2: Expense Ledger & Multi-Currency Ingestion (Micro-Component B)**
  Create claim and line structures, configure categories/exchange attributes, and enforce record mutation locks.
- **Task 3: Policy Compliance Interceptor Middleware (Micro-Component C)**
  Implement the compliance rules, threshold checks, violation interceptors, and high-precision currency conversions.
- **Task 4: Settlement Reimbursement Router & UI Grid (Micro-Component D)**
  Build TSX workbook interfaces, receipt dropzones, native settlement routers, and encrypted SQLite audit ledgers.

## Steps
1. **Define Trip Models:** Implement the `TravelTripRecord` struct in Rust (`Origin`, `Destination`, `DepartureDate`, `ReturnDate`, `BusinessPurpose`).
2. **Setup Workflow Stages:** Implement the `ArrangementStage` enum (`Draft`, `PendingApproval`, `Booked`).
3. **Link Travel Dependencies:** Program validator bounds ensuring travel-dependent expense claims can only link to approved pre-travel trip IDs.
4. **Build Expense Structures:** Construct `ExpenseReportNode` and `ExpenseLineItem` structs in Rust to log claims and lines.
5. **Configure Expense Fields:** Set up fields for expense categories (`Lodging`, `Meals`, `Airfare`, `LocalTransit`), transaction currencies, local exchange rates, and receipt attachment hashes.
6. **Enforce Mutation Locks:** Write check guards returning error flags when updates are attempted on locked, closed, or processed expense records.
7. **Create Compliance Function:** Build the `evaluate_expense_compliance` native Rust function.
8. **Enforce Role Thresholds:** Add compliance rules evaluating daily meal or travel category limits against the claimant's grade level.
9. **Intercept Violations:** Code the threshold check to auto-flag `Policy Violation: Out of Bounds` unless accompanied by a justification string and resolved by an approver with `AUDIT_FINANCE` clearance.
10. **Apply Decimal Precision:** Verify currency rate conversions enforce 4-decimal precision inside all database operations.
11. **Design TSX Workbook:** Build frontend components in `src/modules/expense/` containing claim logs and reviewer panels.
12. **Integrate Receipt Dropzone:** Implement a file dropzone that calculates the cryptographic hash of uploaded receipts locally before transit.
13. **Write Settlement Router:** Implement the settlement logic compiling finalized, approved expense amounts.
14. **Write SQLite Audit Log:** Save transactions to the encrypted SQLite database with immutable trail logs (`timestamp`, `approver_id`, `original_amount`, `approved_amount`).
15. **Establish Sync Handlers:** Wire up the local change queues to synchronize state across devices and the central sync hub.

## Rules
- Direct database writes from TSX are forbidden.
- Currency conversions must use high-precision types and enforce exactly 4-decimal points in Rust operations.
- Checked or locked reimbursement records must never be modified under any condition; return error codes instead.
- Every claim submission and approval must be signed, verified via firewall gates, and written to the immutable ledger.
- Receipt file integrity must be validated via SHA-256 hashes prior to sync transit.

## Information
- **Architectural Bitmask Definitions (ExpenseClearance):**
  * `ExpenseClearance::SUBMIT_CLAIM      = 0b00000001` (Base employee capability to log travel expense claims, upload receipts, and draft trip requests)
  * `ExpenseClearance::RECONCILE_REPORTS = 0b00000002` (Line manager or supervisor authority to review, flag, or approve subordinate claims)
  * `ExpenseClearance::AUDIT_FINANCE      = 0b00000004` (Finance auditor clearance to execute structural policy overrides, perform spot audits, and release payouts)
  * `ExpenseClearance::MANAGE_POLICIES    = 0b00001000` (Exclusive Module Admin token to configure multi-tier expense caps, define categories, and alter exchange rate parameters)
- **PII & File Verification:** Local receipts are hashed via SHA-256 and encrypted prior to transmission.
- **Workflow State Flow:** Pre-Travel Request (`ArrangementStage::Draft` $\rightarrow$ `PendingApproval` $\rightarrow$ `Booked`) $\rightarrow$ Expense Report Linkage $\rightarrow$ Policy Evaluation (`evaluate_expense_compliance`) $\rightarrow$ Manager Approval $\rightarrow$ Settlement Ledger.
- **Design Transit Architecture Diagram:**
  ```text
  [ .TSX EXPENSE DASHBOARD ]              [ CRYPTO-IPC TRANSIT ]             [ NATIVE FINANCIAL MIDDLEWARE ]
  
  +------------------------------------+                                      +------------------------------------+
  | Expense & Travel Claims UI         |                                      | Stateful Policy Enforcement Engine |
  |                                    |       Dispatches Claim Payload       |                                    |
  | - Drag-and-Drop Receipt Ingestion  | ==================================>  | 1. Evaluates Spending Cap Rules    |
  | - Trip Request Allocation Forms    |                                      | 2. Checks Cryptographic Timestamps |
  | - Manager Reconciliation Views     |                                      | 3. Writes Audited Claims to Ledger |
  +------------------------------------+                                      +------------------------------------+
  ```
- **Integrated Micro-Components Map:**
  ```text
  +--------------------------------------------------------------------------------------------------------+
  |                                      Agentic Execution Stack                                           |
  |                                                                                                        |
  |  [Micro-Component A: Request Registry]  ===> Coordinates Pre-Travel Trip Requests and custom parameters|
  |  [Micro-Component B: Expense Ledger]   ===> Captures individual line items, categories, and currency mapping|
  |  [Micro-Component C: Policy Interceptor] ===> Runs dynamic compliance check gates against spending caps |
  |  [Micro-Component D: Settlement Router] ===> Processes approved claims into multi-currency payroll logs|
  +--------------------------------------------------------------------------------------------------------+
  ```

## Output
- **Backend Rust Modules:** `src-tauri/src/modules/expense.rs`
- **TypeScript Shared Types:** `src/types/expense.ts`
- **Frontend TSX Components:** Workbooks, dropzones, and auditing panels under `src/modules/expense/`
- **Local Database & Ledger:** Encrypted SQLite schemas and ledger tables tracking expense records and hash logs.

## Backend, Frontend Sync Live Desktop, Mobile and Web
To ensure real-time coordination and functional parity with Zoho HRMS, the expense module implements a three-tier sync architecture supporting Tauri Desktop, Mobile, and Web interfaces.

### Offline Queues in rusqlite
- **Local SQLite Queue:** Both Desktop (using native `rusqlite`) and Mobile clients maintain an encrypted local queue of pending expense mutations, claim submissions, and receipt metadata when disconnected.
- **Payload Structure:** Each transaction is serialized as a JSON string, bound to a monotonic sequence ID, and cryptographically signed with the workstation/device's private key.
- **FIFO Processing:** Once connectivity is restored, the queue is drained sequentially in FIFO order, transmitting payloads to the central sync hub.

### Bearer Token Sync
- **Authentication:** All client requests are authenticated using HMAC-SHA256 Bearer tokens issued upon successful authentication.
- **Dynamic Re-issuance:** Tokens are re-issued and updated across all active devices on any security privilege change to eliminate session fixation risks.
- **IPC & WebSocket Transport:** Desktop client transactions utilize secure IPC calls, while Mobile and Web clients leverage WebSocket connections authenticated with the Bearer token.

### Conflict Resolution
- **Timestamp & Clock Monotonicity:** Reconciler utilizes high-resolution temporal tracking and sequence numbers.
- **LWW Strategy:** Last-Write-Wins (LWW) is enforced. If concurrent updates to the same field occur, the transaction with the most recent authenticated timestamp is applied, provided the signature is valid.
- **Clock-Tampering Mitigation:** To prevent clock-manipulation attacks, transaction timestamps must fall within a strict skew window compared to the hub's network time protocol (NTP) clock. Out-of-bounds updates are rejected and flagged for manual resolution.

### G1-G7 Firewall Validation Gates
Every request, whether coming from a desktop IPC command or a remote HTTP/WebSocket hub endpoint, must pass through the AEGIS firewall:
- **G1 (Identity):** Validates Bearer token signature and workstation/session fingerprint.
- **G2 (Envelope):** Confirms monotonic nonces and enforces payload size caps (≤ 256 KB).
- **G3 (Sanitize):** Applies NFC unicode normalization and null-byte stripping.
- **G4 (Injection):** Intercepts SQL, scripts, or path traversal elements.
- **G5 (Authz):** Checks `ExpenseClearance` bitmask permissions (e.g. `SUBMIT_CLAIM`, `AUDIT_FINANCE`, `MANAGE_POLICIES`) and verifies record ownership (anti-IDOR).
- **G6 (Resource):** Applies token-bucket rate limits and prevents integer overflows.
- **G7 (Egress):** Redacts fields, signs output, and appends to the immutable audit ledger.

### SSE Channels and Network Pools
- **Live Sync Channel:** Server-Sent Events (SSE) channels push live updates from the Axum sync hub (`server/`) to connected desktop and web clients in real time.
- **Connection Pools:** The system manages client-side connection pools to reuse HTTP connections. Reconnection attempts are governed by exponential backoff (starting at 1s up to 60s) to avoid server resource exhaustion.