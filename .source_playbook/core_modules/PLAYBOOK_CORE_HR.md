# Claude Code Playbook: Core HR & Employee Database System Design

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Core HR & Employee Database (ESS) |
| **Module ID** | `core-hr` |
| **Purpose** | Master employee record store and self-service portal with strict PII isolation. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_CORE_HR.md` |
| **Frontend** | `src/modules/core-hr/` |
| **Native Core** | `src-tauri/src/modules/core_hr.rs` |
| **Shared Types** | `src/types/core-hr.ts` |
| **Permission Prefix** | `ESSAccessControl::*` |

**Triggers — load this module when:**
- Any task touches employee profiles, PII fields, or the master `EmployeeRecord` schema.
- Another module needs identity, reporting-line, or department data (this is the root data module).

**Dependencies:** `rbac` (clearance enforcement) · IPC firewall (`.source_playbook/Middleware/plan.md`).

**Rules & Constraints:**
- `.tsx` is presentation-only; every mutation crosses `apply_profile_self_service_update` in Rust.
- Sensitive fields (`personal_address`, `banking_routing_token`) live in isolated struct fields, encrypted at rest, wiped from runtime memory post-transaction.
- Self-edit only, unless caller holds `MANAGER_REVIEW`; every mutation lands in the append-only audit ledger.

**Architecture — expected output:**
`TSX profile grid (bitmask-driven fields)` → `IPC firewall gates` → `Rust: regex sanitation + identity constraint + bitflags check` → `encrypted SQLite + audit ledger (before/after hashes)`

---

## Role
The platform architect and full-stack implementation team for the Core HR (`core-hr`) module. This role involves establishing a local-first, zero-trust profile management, self-service, and lifecycle state transition environment that strictly isolates PII fields, enforces bitmask clearances, and ensures cryptographically secure state synchronization across Desktop, Mobile, and Web surfaces.

## Clear Goals
- Establish a zero-trust, local-first Employee Database and Employee Self-Service (ESS) platform.
- Ensure strict compliance for sensitive PII elements (banking tokens, addresses) using resting encryption.
- Synchronize database modifications securely and conflict-free across Tauri Desktop, Web, and Mobile.
- Route all data mutations through AEGIS native firewall validation gates and log them in an append-only audit ledger.
- Enforce the employee lifecycle state transition engine (`PreOnboarding` -> `Active` -> `ExitInProgress` -> `Terminated`) along with their direct access control side effects.

## Constraints
- The frontend (`.tsx` layer) is presentation-only; direct database or storage writes from the UI are strictly prohibited.
- Every profile mutation must be processed natively via `apply_profile_self_service_update` in Rust.
- PII elements (`personal_address`, `banking_routing_token`) must reside in isolated struct fields, encrypted at rest, and explicitly cleared from runtime memory immediately post-transaction.
- Standard users are locked to self-editing their own profiles unless they possess the `MANAGER_REVIEW` clearance bit.
- Every state mutation must be recorded in the append-only audit ledger with cryptographic hashes.
- Employee lifecycle state transitions must strictly follow the sequential, non-reversible path: `PreOnboarding` -> `Active` -> `ExitInProgress` -> `Terminated`.
- The transition to `Active` must be the exclusive mechanism to unlock ESS login credentials, activate payroll processing, and grant attendance capabilities via the `AttendanceClearance::CAN_PUNCH` bitflag.
- The transition to `Terminated` must immediately and automatically trigger total session and token revocation across all Desktop, Mobile, and Web clients.

## Success Criteria
- Compiling `EmployeeRecord` structure in Rust with correct bitflag definitions using the `bitflags` crate.
- Clean type-sync mappings ensuring TypeScript interfaces mirror Rust model layouts and bitmask permissions exactly.
- Validation patterns inside native middleware block all scripting, comment, and path traversal injections.
- Successful database reads automatically mask sensitive fields in response payloads unless elevated permissions are present.
- High-fidelity state consistency across Web, Mobile, and Desktop platforms, validating offline edits retroactively.
- Audit ledger maintains an unbroken hash chain that fails validation on any tamper attempts.
- Complete execution of the lifecycle transition pipeline, verifying that transitioning to `Active` provisioning and transitioning to `Terminated` revocation work with zero latency across all surfaces.

## Task
- **Task 1: Native Data Struct Definition & Type Parity**
  Construct the Rust data structures and mapping vectors for authorization flags (incorporating both `ESSAccessControl` and `AttendanceClearance::CAN_PUNCH`), validating parity with TS types, and defining the employee lifecycle state enum (`PreOnboarding`, `Active`, `ExitInProgress`, `Terminated`).
- **Task 2: IPC Input Sanitation & Validation Middleware**
  Implement the validation interceptor, input sanitation checks, self-edit/manager rules, and multi-device sync logic.
- **Task 3: Encrypted Storage & Immutable Ledger Auditing**
  Provide encrypted database tables, memory sanitization, and cryptographically verified audit tracking.
- **Task 4: TSX Frontend Self-Service Console**
  Create permission-aware components that adapt to permission bitmasks and handle client-side validations.
- **Task 5: Lifecycle State Machine & Active Session Invalidation**
  Implement the state machine controller in the native layer to orchestrate state transitions and broadcast termination/revocation commands across active network channels.

## Steps
1. **Define Rust Models:** Construct the Rust `EmployeeRecord` struct containing public profile fields, sensitive PII, and lifecycle state status (`PreOnboarding`, `Active`, `ExitInProgress`, `Terminated`).
2. **Setup Bitflags:** Map permissions using the `bitflags` crate for `ESSAccessControl` (e.g. `READ_PROFILE`, `WRITE_PERSONAL`, `WRITE_FINANCIAL`, `MANAGER_REVIEW`) and `AttendanceClearance` (specifically `CAN_PUNCH`).
3. **Execute Type Synchronization:** Run generator scripts to produce TypeScript models in `src/types/core-hr.ts` matching the Rust models.
4. **Implement Request Gate:** Write `apply_profile_self_service_update` inside `src-tauri/src/modules/core_hr.rs` to catch IPC mutations.
5. **Integrate Validation Logic:** Add regex filters inside the command handler to strip out tag wrappers and character-injection sequences.
6. **Enforce Identity Bound:** Check session context to assert that the logged-in user is editing their own record, unless `MANAGER_REVIEW` is set.
7. **Embed State Transition Constraints:** Validate that requested status changes strictly transition from `PreOnboarding` -> `Active` -> `ExitInProgress` -> `Terminated`.
   - On transition to `Active`: provision ESS credentials, grant `AttendanceClearance::CAN_PUNCH`, and unlock payroll eligibility.
   - On transition to `Terminated`: force-revoke credentials and invalidate all tokens/sessions on all interfaces.
8. **Write to Encrypted SQLite:** Store updated fields into the SQLite database, encrypting columns containing addresses or tokens.
9. **Log to Audit Ledger:** Append a ledger record containing the timestamp, user ID, modified field/state, and both before/after hashes.
10. **Wipe Sensitive Memory:** Clear variable contents representing unencrypted PII from memory immediately after storage.
11. **Build Profile Grid UI:** Design the UI using TSX, enabling/disabling form sections depending on active bitmask rules.
12. **Run UI Validation Check:** Set up React-level validations to check formatting bounds prior to dispatching command parameters over Tauri's bridge.
13. **Configure Sync Handlers:** Wire up the local change queue to communicate updates with the central sync hub.

## Rules
- Direct database writes from TSX are forbidden.
- Always use prepared statements with parameter binding (no formatted SQL strings).
- Mask sensitive field values by default in query outputs unless explicitly authorized.
- Erase PII memory strings using secure zeroing techniques before function exit.
- Apply G1-G7 firewall checks to every incoming request at the client and server levels.
- Do not allow any backwards or non-sequential transitions in the employee lifecycle state.
- Ensure `PreOnboarding` records cannot punch in/out (`AttendanceClearance::CAN_PUNCH` must remain disabled).
- Instantly drop sessions and blacklist bearer tokens across Web, Mobile, and Desktop upon transition to `Terminated`.

## Information
- **Architectural Bitmask Definitions (ESSAccessControl & AttendanceClearance):**
  * `ESSAccessControl::READ_PROFILE    = 0b00000001` (View corporate lookup vectors)
  * `ESSAccessControl::WRITE_PERSONAL  = 0b00000010` (Modify own basic field values)
  * `ESSAccessControl::WRITE_FINANCIAL = 0b00000100` (Modify sensitive banking information)
  * `ESSAccessControl::MANAGER_REVIEW  = 0b00001000` (Elevate visibility across reporting lines)
  * `AttendanceClearance::CAN_PUNCH     = 0b00010000` (Allow shift clock-in/out via biometric/geofenced channels)
- **Lifecycle Transitions:**
  * `PreOnboarding`: Initial state. Profile exists, but self-service credentials, attendance punching, and payroll processing are locked.
  * `Active`: Fully onboarded state. Unlocks login credentials, enables `AttendanceClearance::CAN_PUNCH`, and initiates payroll systems.
  * `ExitInProgress`: Transition state where exit procedures are running. Read access may remain, but attendance and financial editing permissions are phased out.
  * `Terminated`: Final state. Triggers immediate session revocation and permanent account locking.
- **PII Storage:** ChaCha20-Poly1305 is used for local client column encryption.
- **Audit Verification:** Boot checks verify ledger hash chains (`entry_hash = H(prev_hash || entry)`).

## Output
- **Backend Rust Implementation:** `src-tauri/src/modules/core_hr.rs`
- **TypeScript Core Typings:** `src/types/core-hr.ts`
- **Frontend Components:** UI layout and form validation inside `src/modules/core-hr/`
- **Database Architecture:** Local SQLite schema definitions, state machine validation layers, and ledger mapping logic.

## Backend, Frontend Sync Live Desktop, Mobile and Web
To ensure real-time coordination and functional parity with Zoho HRMS, the core-hr module implements a three-tier sync architecture supporting Tauri Desktop, Mobile, and Web interfaces.

### Offline Queues in rusqlite
- **Local SQLite Queue:** Both Desktop (using native `rusqlite`) and Mobile clients maintain an encrypted local queue of pending profile mutations when disconnected.
- **Payload Structure:** Each transaction is serialized as a JSON string, bound to a monotonic sequence ID, and cryptographically signed with the workstation/device's private key.
- **FIFO Processing:** Once connectivity is restored, the queue is drained sequentially in FIFO order, transmitting payloads to the central sync hub.
- **State Transition Sync:** Changing state updates must be synchronized as atomic transactions to prevent out-of-order execution or desynchronization of clearances.

### Bearer Token Sync
- **Authentication:** All client requests are authenticated using HMAC-SHA256 Bearer tokens issued upon successful authentication.
- **Dynamic Re-issuance:** Tokens are re-issued and updated across all active devices on any security privilege change to eliminate session fixation risks.
- **IPC & WebSocket Transport:** Desktop client transactions utilize secure IPC calls, while Mobile and Web clients leverage WebSocket connections authenticated with the Bearer token.
- **Instant Revocation Execution:** When an employee transitions to `Terminated`, a global revocation event is broadcast. The Axum central sync hub immediately blacklists the Bearer token, closes the corresponding WebSocket connection, and sends SSE commands to Desktop, Mobile, and Web clients to drop local state and force-logout.

### Conflict Resolution
- **Timestamp & Clock Monotonicity:** Reconciler utilizes high-resolution temporal tracking and sequence numbers.
- **LWW Strategy:** Last-Write-Wins (LWW) is enforced. If concurrent updates to the same field occur, the transaction with the most recent authenticated timestamp is applied, provided the signature is valid.
- **Lifecycle Monotonicity:** State transitions take priority over general field changes. No conflicting LWW field updates are accepted if the record has moved to `Terminated` or `ExitInProgress`.
- **Clock-Tampering Mitigation:** To prevent clock-manipulation attacks, transaction timestamps must fall within a strict skew window compared to the hub's network time protocol (NTP) clock. Out-of-bounds updates are rejected and flagged for manual resolution.

### G1-G7 Firewall Validation Gates
Every request, whether coming from a desktop IPC command or a remote HTTP/WebSocket hub endpoint, must pass through the AEGIS firewall:
- **G1 (Identity):** Validates Bearer token signature and workstation/session fingerprint.
- **G2 (Envelope):** Confirms monotonic nonces and enforces payload size caps (≤ 256 KB).
- **G3 (Sanitize):** Applies NFC unicode normalization and null-byte stripping.
- **G4 (Injection):** Intercepts SQL, scripts, or path traversal elements.
- **G5 (Authz):** Checks `ESSAccessControl` and lifecycle state validity (e.g., blocking invalid transitions, confirming `CAN_PUNCH` is only enabled in `Active` status), and verifies record ownership (anti-IDOR).
- **G6 (Resource):** Applies token-bucket rate limits and prevents integer overflows.
- **G7 (Egress):** Redacts fields, signs output, and appends to the immutable audit ledger.

### SSE Channels and Network Pools
- **Live Sync Channel:** Server-Sent Events (SSE) channels push live updates from the Axum sync hub (`server/`) to connected desktop and web clients in real time.
- **Revocation Broadcast:** Real-time connection pools listen on SSE channels. If a `Terminated` event payload is received, the frontend immediately wipes local memory caches, destroys indexedDB stores, and routes the interface back to the login screen.
- **Connection Pools:** The system manages client-side connection pools to reuse HTTP connections. Reconnection attempts are governed by exponential backoff (starting at 1s up to 60s) to avoid server resource exhaustion.