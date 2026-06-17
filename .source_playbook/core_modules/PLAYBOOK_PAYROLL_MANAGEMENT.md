# Claude Code Playbook: Local-First Core Payroll & Compensation Processing Engine

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Core Payroll Processing Engine |
| **Module ID** | `payroll` |
| **Purpose** | Gross-to-net pay runs with statutory deductions (TDS, PF, ESI, PT), LOP sync, and locked payment files. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_PAYROLL_MANAGEMENT.md` |
| **Frontend** | `src/modules/payroll/` |
| **Native Core** | `src-tauri/src/modules/payroll.rs` |
| **Shared Types** | `src/types/payroll.ts` |
| **Permission Prefix** | `PayrollClearance::*` |

**Triggers — load this module when:**
- Running, configuring, or debugging pay runs, payslips, tax declarations, or bank files.
- `attendance`/`leave` LOP data or `compensation`/`expense` outputs must flow into pay.

**Dependencies:** `rbac` · `compensation` (structures) · `attendance` + `leave` (LOP source of truth) · `expense` (reimbursements).

**Rules & Constraints:**
- LOP counts are pulled from native attendance/leave tables — never from frontend state.
- Statutory math to 4-decimal precision in Rust; pay runs blocked until LOP check confirms.
- Closed batches are immutable; bank files generated locked and encrypted.

**Architecture — expected output:**
`TSX pay center` → `IPC firewall gates` → `Rust: pull_unpaid_leave_metrics + calculate_statutory_deductions + batch executor` → `encrypted SQLite immutable pay-run ledger + locked bank advice files`

---

## Role

The **Core Payroll Processing Engine** acts as the definitive financial math and policy enforcer for the `employee-tracker` OS. Operating within a local-first, zero-trust framework, this module handles all gross-to-net salary calculations, statutory compliance deductions (TDS, PF, ESI, PT), loss-of-pay (LOP) synchronizations, and secure payout file generation. It ensures that no financial logic, tax rules, or clearance checks are evaluated or trusted on the client UI layer, processing all computations inside the native Rust core.

## Clear Goals

- **Statutory Deductions Compliance:** Automatically calculate employee/employer splits for Provident Fund (PF), Employee State Insurance (ESI), Professional Tax (PT), and Tax Deducted at Source (TDS).
- **Pro-Rata Loss-of-Pay (LOP) Integration:** Synchronize leave and attendance data directly from native tables to reduce gross earnings proportionally before running calculations.
- **Salary Structure Management:** Provide custom component matrices (Basic, HRA, Special Allowance, Bonuses) configurable by department, designation, and company legal entity templates.
- **Tamper-Proof Batch Processing:** Execute pay runs that generate locked, encrypted bank advice files (such as SIF format) and write immutable transaction logs.
- **Multi-Surface Integrity:** Ingest tax declaration proofs from Mobile, Web, and Desktop interfaces, ensuring identical validation rules apply across all three environments.

## Constraints

- **Single-Source LOP Data:** Loss-of-Pay day metrics must be fetched directly from native SQLite databases (Attendance/Leave) — frontend counters are strictly ignored.
- **Calculation Precision:** All gross-to-net financial calculations must maintain a precision of 4 decimal places in Rust to avoid rounding errors.
- **Process Blocking:** Pay runs are strictly blocked from executing until the LOP verification check is performed and confirmed.
- **Historical Immutability:** Closed and approved payroll batches are completely immutable. Once set to an approved status, records in the SQLite pay-run ledger are locked against all modifications.
- **Output Safety:** Generated bank advice or SIF files must be locked and encrypted immediately upon creation.
- **Zero-Trust Firewall Gates:** Access controls and checks must pass through the AEGIS IPC firewall gates (G1-G7) inside the native Rust core.
- **PII Integrity:** No unencrypted personally identifiable information (PII) or banking details are allowed to escape into standard log outputs.

## Success Criteria

- **Deduction Accuracy:** Gross-to-net calculations match official statutory slabs to exactly 4 decimal places without precision drifting.
- **Clearance Isolation:** Non-authorized requests without proper `PayrollClearance` bitmasks are blocked at the AEGIS IPC gates.
- **Audit Completeness:** All pay run events, modifications to salary templates, and rejected attempts are logged cleanly to the G7 audit ledger.
- **File Encryption Validation:** Bank advice files are outputted in an encrypted structure that cannot be modified post-generation.
- **Unified Sync Verification:** Multi-surface operations (Web, Mobile, Desktop) successfully synchronize states, schemas, and declaration files without conflict.

## Task

### Task 1: Micro-Component A - Salary Component Matrix & Custom Templates
* **Action:** Construct a structured Rust schema for payment allocations (`ComponentTemplate`) tracking pre-tax and post-tax items (`BasicPay`, `HouseRentAllowance`, `SpecialAllowance`, `Bonus`).
* **Action:** Implement a validation template selector to group configurations by department, designation, and company legal entities.
* **Action:** Restrict editing permissions on active component models to users holding the `REVIZE_CONFIG` token.

### Task 2: Micro-Component B - Loss-of-Pay (LOP) Synchronizer Middleware
* **Action:** Program a data processing link called `pull_unpaid_leave_metrics` within the Rust native core layer.
* **Action:** Configure the tool to pull raw data points directly from local Attendance and Leave tables, tracking actual unpaid absences without relying on frontend state values.
* **Action:** Write a pro-rata calculation rule that automatically scales down gross earnings based on calculated LOP day allocations before processing downstream tax deductions.
* **Verification:** Ensure that attempting to process a pay run before confirming LOP checks triggers a clear error flag.

### Task 3: Micro-Component C - Compliance Calculation Middleware (TDS, PF, ESI, PT)
* **Action:** Build a secure processing engine named `calculate_statutory_deductions` within the Rust core.
* **Action:** Implement accurate percentage rules to isolate employee and employer contribution splits (such as Provident Fund or Employee State Insurance limits).
* **Action:** Create a calculation layer to project Tax Deducted at Source (TDS) variables using employee financial declarations and local legal entity regulations.
* **Verification:** Confirm that gross-to-net financial calculations handle decimal allocations up to 4 points to avoid precision drifting.

### Task 4: Micro-Component D - Pay Run Batch Execution & Layout (TSX)
* **Action:** Build a split-screen payroll manager interface in the TSX layer containing an employee payroll profile grid, a tax workspace page, and a batch payment processing dashboard.
* **Action:** Write a secure file generator command in Rust to bundle processed salary totals into locked bank payout advice files or SIF structures.
* **Action:** Build an immutable ledger system inside local encrypted SQLite tables to log all closed payment records, completely locking historical data once a batch is set to an approved status.

## Steps

1. **Implement Core Datatypes:** Write `src/types/payroll.ts` and the equivalent Rust structs in `src-tauri/src/modules/payroll.rs` representing the component models and pay runs.
2. **Setup Clearance Bitmasks:** Define permission values for `PayrollClearance` on the native core and IPC middleware layer.
3. **Establish LOP Connectors:** Code the native database handler in Rust to execute SQL queries on the Attendance and Leave tables to verify unpaid leaves.
4. **Develop Statutory Logic:** Write the math engine for PF, ESI, PT, and TDS calculations utilizing 4-decimal precision values.
5. **Create Front-End Interface:** Build the layout modules under `src/modules/payroll/` with the split-screen profile, tax workspaces, and batch actions.
6. **Integrate IPC Commands:** Link the frontend forms and batch triggers to the native Rust endpoints, applying the G1-G7 firewall gates.
7. **Write Lock & Encrypt Logic:** Add the bank file generator function that outputs AES-encrypted files and logs records to the local SQLite ledger.
8. **Configure Sync Operations:** Build database handlers to queue sync records and implement conflict resolution strategies for offline states.

## Rules

- **Access Controls & Clearance Bitmasks:**
  * `PayrollClearance::VIEW_PAYSLIPS     = 0b00000001` (Base employee self-service access to view payment history and tax projections)
  * `PayrollClearance::DECLARE_TAX       = 0b00000002` (Employee capacity to submit tax investment declarations and proof files)
  * `PayrollClearance::EXECUTE_PAY_RUN   = 0b00000100` (Payroll Manager authority to calculate, withhold, or release monthly batches)
  * `PayrollClearance::REVIZE_CONFIG     = 0b00001000` (Administrative token to adjust structural component weightages or alter legal entity parameters)
- **Zero-Trust Math:** All calculations and data validations must occur inside the native Rust core, never inside Javascript or Typescript.
- **Verification Priority:** LOP counts must match verified native records before any pay runs can be executed.
- **Audit Logs:** Any unauthorized or failing payroll actions must trigger immediate logging in the G7 audit ledger.
- **PII Enforcement:** Salary and banking details must remain encrypted inside local SQLite DBs and in transit.

## Information

### Hybrid Sync Posture & Parity
To compete with Zoho's core payroll processing, the payroll module enforces:
1. **Multi-Surface Tax Proof Ingestion:** Employees can declare investments and upload receipt proof files via Mobile (image capture), Website (web dashboard), or Desktop (Tauri vault). Claims are validated at the G2 gate and stored securely.
2. **Synchronized Deductions & Calculations:** Legal entity parameters and statutory rate configurations (Provident Fund, ESI, Income Tax slabs) are managed centrally at the sync hub. Local clients cache active tax slabs to perform real-time local projections offline.
3. **AEGIS Firewall Constraints:** Viewing payslips is self-only (G5 anti-IDOR check). Executing pay runs requires `PayrollClearance::EXECUTE_PAY_RUN` (G5), and config changes require `PayrollClearance::REVIZE_CONFIG` (G5), with all transactions recorded in the G7 audit ledger.

### Architectural Diagram
```
[ .TSX PORTAL UI LAYER ]               [ ENCRYPTED IPC BRIDGE ]             [ NATIVE RUST PAYROLL ENGINE ]
+------------------------------------+                                      +------------------------------------+
| Employee Pay Center Panel          |                                      | Stateful Gross-to-Net Middleware   |
|                                    |    JSON Bulk Processing Sync Request |                                    |
| - View Structural Component Items  | ==================================>  | 1. Pulls Un-tampered LOP Day Counts|
| - Tax Investment Declaration Forms |                                      | 2. Processes Strict Statutory Math |
| - Net Salary Expense Output Grid   |                                      | 3. Commits Signed Pay Runs to DB   |
+------------------------------------+                                      +------------------------------------+
```

### Integrated Micro-Components Map
- **Micro-Component A: Structure Matrix** -> Configures component templates (Basic, HRA, Allowances).
- **Micro-Component B: Sync Processing** -> Pulls LOP data points from active time & attendance tables.
- **Micro-Component C: Statutory Guard** -> Computes legal deductions (Income Tax, PF, ESI, PT splits).
- **Micro-Component D: Batch Execution** -> Generates locked pay run ledgers and encrypted bank lines.

## Output

- **Core Module Core File:** `src-tauri/src/modules/payroll.rs`
- **UI Module Module Path:** `src/modules/payroll/` (including components for profile tables, tax workspace, and batch lists)
- **Data Definitions File:** `src/types/payroll.ts`
- **Locked Banking Files:** Securely encrypted payout/SIF output files.
- **Immutable Table Logs:** Securely signed records written inside local SQLite files.

## Backend, Frontend Sync Live Desktop, Mobile and Web

This section outlines the synchronization architecture linking the Tauri Desktop client, Mobile applications, and Web surfaces back to the central Hub API.

### Offline Queue in SQLite (`rusqlite`)
- **Local SQLite Outbox:** The Tauri Desktop client utilizes a local `pending_payroll_sync` queue table managed via `rusqlite`.
- **Payload Queueing:** Operations performed offline (such as tax proof file declarations, metadata edits, or salary configuration changes) are serialized into JSON and stored alongside binary blobs in the local queue.
- **Resync Trigger:** Upon reconnecting, the sync daemon sequentially flushes queue items to the server using HTTP POST requests, retaining items if the server reports a temporary outage (5xx) and deleting them only after receiving a successful 200 OK receipt.
- **Mobile/Web Offline States:** The mobile app mirrors this behavior with an encrypted SQLite database via SQLCipher, while the web dashboard implements an IndexedDB fallback store that holds operations until online status is restored.

### Bearer Token Sync
- **Authentication Headers:** All sync requests require a cryptographically signed Bearer JWT token in the `Authorization` header.
- **Token Exchange:** Local desktop clients fetch this token via secure IPC from the OS keychain, while web/mobile clients fetch it from the authenticated session store.
- **End-to-End Encryption:** The transmission channel enforces TLS 1.3. For payloads containing sensitive payroll data or PII, a hybrid encryption protocol is applied: data is encrypted using AES-256-GCM locally, and the temporary AES key is wrapped via RSA-2048 using the server's public key before transit.

### Conflict Resolution Strategy
- **Last Write Wins (LWW):** Salary configurations and legal templates use a timestamp-based, cryptographically signed LWW strategy. The server validates the client's signature before adopting structural changes.
- **Additive Ledger Accumulation:** Financial transactions (such as payslips, active pay run periods, and deduction tables) reject any standard overwriting. All conflicts are resolved by maintaining an immutable chronological ledger: historical values are locked, and changes are appended as signed adjustments or balance carries.

### G1-G7 Firewall Validation Gates
Every request crossing the client-server boundary must pass through the AEGIS gate chain:
- **G1 (Rate Limit & Protocol):** Rejects invalid protocols and enforces rate limit caps (e.g., maximum 60 sync operations/min per user).
- **G2 (Payload Integrity):** Validates the JSON schema and checks tax proof uploads against strict MIME type rules and file size limits (max 5MB, PDF/JPEG/PNG only).
- **G3 (Session Validation):** Cryptographically verifies the Bearer Token and verifies session expiration.
- **G4 (Role & ACL Mapping):** Ensures the user's role mappings match required parameters before exposing endpoints.
- **G5 (Context & Resource Clearance):** Verifies the `PayrollClearance` bitmask. Views check for `VIEW_PAYSLIPS` (0b00000001) or specific owner IDs (IDOR prevention). Executions verify `EXECUTE_PAY_RUN` (0b00000100). Configuration updates verify `REVIZE_CONFIG` (0b00001000).
- **G6 (Business Rules):** Validates mathematical boundaries (e.g., PF contribution limits) and prevents pay execution if LOP counts mismatch attendance tables.
- **G7 (Immutable Audit):** Commits a signed record of the processed operation (or firewall violation) to the append-only database audit log.

### SSE Channels and Connection Pools
- **Real-Time Push Notifications:** Server-Sent Events (SSE) establish long-lived connections from the Hub to all active clients (Desktop, Web, Mobile). The hub pushes execution progress, tax proof verification states, and lock-period notices through the channel.
- **Client Connection Pools:** The desktop Rust core uses `r2d2` to pool local SQLite database connections, optimizing asynchronous reads during heavy UI calculations.
- **Network Pools:** Outbound sync actions utilize a dedicated client pool configured with automatic keep-alive headers and exponential backoff retry parameters to optimize network utilization.