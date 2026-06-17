# Claude Code Playbook: Leave Management & Dynamic Accrual System

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Leave Management & Dynamic Accruals |
| **Module ID** | `leave` |
| **Purpose** | Tamper-resistant leave balances, tenure-based accruals, blackout policies, and approval state machine. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_LEAVE_MANAGEMENT.md` |
| **Frontend** | `src/modules/leave/` |
| **Native Core** | `src-tauri/src/modules/leave.rs` |
| **Shared Types** | `src/types/leave.ts` |
| **Permission Prefix** | `LeaveClearance::*` |

**Triggers — load this module when:**
- Implementing time-off requests, balances, accrual math, or blackout calendars.
- `payroll` needs LossOfPay conversion or `attendance` data affects balances.

**Dependencies:** `rbac` · `core-hr` · `attendance` (presence) · feeds `payroll` (LOP).

**Rules & Constraints:**
- Balances are a financial liability — all accrual/adjustment math runs in Rust only.
- Pending requests reserve days to block overlapping duplicates; over-balance requests auto-convert to `LossOfPay`.
- Blackout overlaps rejected unless caller holds `ADMIN_OVERRIDE`.

**Architecture — expected output:**
`TSX calendar grid + team presence` → `IPC firewall gates` → `Rust: validate_leave_policy + accrual validator + approval state machine` → `encrypted SQLite balance ledger`

---

## Role
Senior Full Stack Developer & Leave Module Architect specializing in local-first, tamper-resistant Leave and Time-Off Management.

## Clear Goals
- Establish a local-first, tamper-resistant Leave and Time-Off Management Module capable of running complex allocation metrics, policy constraints, and multi-tiered approvals offline.
- Enforce Zoho HRMS leave parity (dynamic accrual rules, multi-level approvals, carry-forward caps, and Loss-of-Pay conversions).
- Ensure dynamic and secure synchronization of leave state across Desktop (Tauri), Mobile, and Web platforms.

## Constraints
- Balances are a financial liability — all accrual/adjustment math runs in Rust only.
- Pending requests reserve days to block overlapping duplicates; over-balance requests auto-convert to `LossOfPay`.
- Blackout overlaps rejected unless caller holds `ADMIN_OVERRIDE`.
- Zero-trust security boundary: Leave configuration edits require `LeaveClearance::ADMIN_OVERRIDE` (G5) and all requests are stored in the hash-chained G7 audit ledger.
- Overlapping or duplicate requests are blocked globally at the hub's G2/G5 gates.
- No calculation logic or direct SQLite access allowed in TSX.

## Success Criteria
- Accurate calculation of complex accrual matrices with zero balance tampering.
- Dynamic tenure-based accruals (e.g., adding `0.05` days per completed shift runtime).
- Successful handling of requests through the stateful lifecycle (`Draft` $\rightarrow$ `PendingManager` $\rightarrow$ `Approved` / `Rejected`).
- Dynamic reservations of pending balance that block overlapping duplicates.
- Blackout dates and regional holidays successfully block requests unless `ADMIN_OVERRIDE` is held.
- Over-balance requests successfully convert to unpaid `LossOfPay` metrics.
- Fully interactive TSX calendar grid and team presence visualization with complete type-sync safety between Rust and TSX.

## Task
- **Task 1: Complex Accrual Matrices & Schema Configuration**
- **Task 2: Multi-Department Approval State Machine**
- **Task 3: Regional Policy & Blackout Date Interceptor**
- **Task 4: TSX Time-Off Dashboard Engine**

## Steps
1. **Build a structural Rust schema** tracking distinct leave asset types (`CasualLeave`, `SickLeave`, `EarnedLeave`, `LossOfPay`) in `src-tauri/src/modules/leave.rs`.
2. **Program a dedicated background mathematical validator method** that applies incremental leave accruals dynamically based on employee tenure parameters (e.g., adding `0.05` days per completed shift runtime).
3. **Enforce maximum carry-forward boundaries and expiration limits** directly within the engine schema definitions.
4. **Implement a stateful workflow processing system** to handle request lifecycles (`Draft` $\rightarrow$ `PendingManager` $\rightarrow$ `Approved` / `Rejected`).
5. **Build a dynamic reservation mechanism** that locks requested days as "Pending Balance" to prevent employees from submitting overlapping duplicate requests for the same date window.
6. **Block processing steps** if a manager attempts an action without holding the `EXECUTE_APPROVALS` bitmask.
7. **Build a validation check named `validate_leave_policy`** within the Rust native core layer to intercept requests.
8. **Build an indexed mapping system** to store regional holidays and high-priority corporate blackout dates.
9. **Program the middleware engine** to block time-off submissions that overlap with a blackout period, unless the active user profile possesses the `ADMIN_OVERRIDE` bitmask flag.
10. **Automatically convert requests** exceeding an account's maximum available allocation into unpaid `LossOfPay` metrics.
11. **Create a virtualized calendar interface grid** in the TSX layout layer to visualize upcoming personal time-off allocations alongside public regional holidays.
12. **Integrate a team presence visualization component** that warns employees if they submit a request for a date range where multiple teammates are already scheduled to be absent.
13. **Establish complete type-sync safety** between Rust bitwise matrices and TSX layout components using automated binding tools (e.g., in `src/types/leave.ts`).

## Rules
- **Role-Based Access Control Bitmasks (`LeaveClearance`):**
  * `LeaveClearance::VIEW_BALANCES     = 0b00000001` (Base employee capability to read personal time-off accounts)
  * `LeaveClearance::SUBMIT_REQUEST    = 0b00000010` (Permission to draft and dispatch request metrics to routers)
  * `LeaveClearance::EXECUTE_APPROVALS = 0b00000100` (Manager authorization to approve or reject subordinate records)
  * `LeaveClearance::ADMIN_OVERRIDE     = 0b00001000` (HR privilege to manually edit balances or bypass blackout dates)
- **Zero-Trust Boundaries:**
  - Standardize role-based access checks using bitmask permissions for all operations.
  - Leave configuration edits require `LeaveClearance::ADMIN_OVERRIDE` validation (G5).
  - All data mutations must write cryptographically chained, immutable log entries to detect and prevent tampering (G7).
- **Execution Location:**
  - All calculation models, balance adjustments, and policy validations are executed exclusively inside the Rust native runtime layer. Do not allow math or direct DB queries in frontend/TSX layers.
  - Web/Mobile client applications must dispatch commands through the API Gateway for processing.

## Information
### Architectural Strategy
Leave balances represent a financial liability for an organization (e.g., encashable leave strings). In local-first desktop environments, browser storage states can be easily falsified. To protect the integrity of the data ledger, all calculation models, balance adjustments, and policy validations are executed exclusively inside the Rust native runtime layer.

### Zoho HRMS Leave Parity & Hybrid Sync Posture
To compete with Zoho's leave administration (e.g., dynamic accrual rules, multi-level approvals, carry-forward caps, and Loss-of-Pay conversions), the leave module enforces:
1. **Multi-Device Leave Application:** Requests can be submitted via Mobile, Website, or Desktop. Overlapping or duplicate requests are blocked globally at the hub's G2/G5 gates.
2. **Accrual Logic Reconciler:** Balance accrual logic runs dynamically on the sync hub and desktop clients. Re-syncing verifies local balances against the hub's master transaction log.
3. **AEGIS Firewall Constraints:** Leave configuration edits require `LeaveClearance::ADMIN_OVERRIDE` (G5) and all requests are stored in the hash-chained G7 audit ledger.

<Image src="image_agent_tag_3179101050551706943" alt="HRMS enterprise dashboard structure highlighting leave balance requests and employee profile data loops" caption="Core HRMS Leave Management Interface Strategy" />

## Output
- **Backend Schema & Logic:** Structural Rust schema, background mathematical tenure validator, state machine, and `validate_leave_policy` interceptor inside `src-tauri/src/modules/leave.rs`.
- **Frontend TSX Dashboard:** Virtualized calendar interface grid, team presence visualization component, and request/approval forms inside `src/modules/leave/`.
- **Type Bindings:** Type-safe models mapped via automated bindings in `src/types/leave.ts` pairing Rust bitmasks and structures to TypeScript.
- **Data Ledger:** Entries committed to local SQLite database and synchronized with the Axum Hub database.

## Backend, Frontend Sync Live Desktop, Mobile and Web
### 1. Sync Architecture
The Leave Management module utilizes a secure, offline-first sync architecture powered by a central Axum Hub API server and multiple client platforms:
- **Tauri Desktop Client:** Integrates a native Rust core storing states in an encrypted local `rusqlite` database.
- **Web SPA:** Persists pending operations in an encrypted browser cache or IndexedDB.
- **Mobile Client:** Utilizes local database storage (e.g. SQLite/Room) for offline-first resilience.

### 2. Offline Queueing & Local Reconciler
- Mutations (e.g., `SUBMIT_REQUEST`, manager approvals) executed offline are written to an outbound sync queue (`outbox` table) locally.
- Each queue item contains a unique transaction UUID, payload hash, action type, timestamp, retry counter, and the user's encrypted session credentials.
- When connection is restored, client background workers drain the queue sequentially.

### 3. Bearer Token Authentication
- All synchronization operations use short-lived JWT Bearer tokens passed in the HTTPS `Authorization` header.
- Token validation is enforced on every sync packet. If token validation fails, sync halts and the client is prompted to renew credentials through the secure authentication endpoint.

### 4. AEGIS Firewall Validation Gates (G1 - G7)
Every synchronized transaction processed by the backend sync hub must clear the following AEGIS security gates:
- **G1 (Authentication Gate):** Cryptographically verifies the request's JWT Bearer token and client signature.
- **G2 (Rate Limiting Gate):** Protects against sync spamming and DDoS by restricting client sync requests per IP and user session.
- **G3 (Sanitization Gate):** Strips any script injection or unauthorized HTML from comments and fields.
- **G4 (Clearance Gate):** Validates RBAC using the bitwise `LeaveClearance` flags. E.g., manager approvals must have `EXECUTE_APPROVALS` set on their caller profile.
- **G5 (Policy Gate):** Runs the policy rules check (`validate_leave_policy`), verifying blackout date boundaries and preventing overlapping requests.
- **G6 (Mathematical Gate):** Executes math validation in Rust to ensure the requested leave balance matches available allocations (and applies `LossOfPay` mapping if exceeded).
- **G7 (Ledger Gate):** Writes the mutation to the backend database as a cryptographically hash-chained append-only transaction, ensuring absolute tamper protection.

### 5. Conflict Resolution & Reconciliation Policy
- **Concurrency Strategy:** The hub acts as the single source of truth using a **server-authoritative ordering model**.
- **Overlap/Collision Handling:** In the event of conflicting requests submitted offline for the same dates, the server evaluates them in order of their original client-recorded creation timestamps. The first valid request that satisfies policy requirements is approved/pending; subsequent conflicting entries are rejected or automatically converted to `LossOfPay` based on remaining allowances.
- **Accrual Overwrites:** To prevent balance skewing from local system time tampering, local balance states are periodically checked against the hub's master transaction log. In case of a variance, the hub's calculated ledger overwrites the local SQLite table.

### 6. Real-Time Status Broadcast (SSE & Network Pools)
- **SSE Channels:** Subscribed clients maintain a Server-Sent Events (SSE) connection (e.g., `/api/v1/leave/sync-stream`) to receive real-time notifications about team presence, approvals, or newly added blackout periods.
- **Fallback Polling:** In poor connectivity scenarios, the sync worker falls back to adaptive polling intervals (60s to 300s) to conserve device battery and server resources.