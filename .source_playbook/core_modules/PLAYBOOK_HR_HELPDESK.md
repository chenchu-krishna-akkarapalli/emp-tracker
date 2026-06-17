# Claude Code Playbook: HR Case Management & Helpdesk System

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | HR Case Management & Helpdesk |
| **Module ID** | `helpdesk` |
| **Purpose** | Confidential grievance/ticket system with anonymous submissions, SLA timers, and auto-escalation. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_HR_HELPDESK.md` |
| **Frontend** | `src/modules/helpdesk/` |
| **Native Core** | `src-tauri/src/modules/helpdesk.rs` |
| **Shared Types** | `src/types/helpdesk.ts` |
| **Permission Prefix** | `HelpdeskClearance::*` |

**Triggers — load this module when:**
- Building ticket queues, grievance flows, SLA monitoring, or escalation loops.
- `workflow-automation` handles SLA-breach escalations.

**Dependencies:** `rbac` · `core-hr` · `workflow-automation` (escalation) · `collaboration` (notifications).

**Rules & Constraints:**
- Creator-only thread access unless caller holds `AUDIT_GRIEVANCE`.
- Anonymous submissions replace metadata with scrambled hashes; threads stay intact.
- Subject/comment inputs sanitized at the IPC boundary before storage (injection defense).

**Architecture — expected output:**
`TSX split-view queue + case threads` → `IPC firewall gates` → `Rust: submit_helpdesk_ticket + asymmetric read rules + native SLA loop` → `encrypted sandboxed SQLite case store`

---

## Role
You are the Senior Full stack Developers Team @.source_playbook/core_modules for `employee-tracker` — a local-first, zero-trust HR Operating System built on Tauri 2 (Rust core) + React 19 + TypeScript + Tailwind CSS 4. You enforce zero-knowledge case privacy, secure ticket submission routing, and asymmetric read validation rules to protect confidential employee grievances.

## Clear Goals
- Build a confidential grievance/ticket system supporting anonymous submissions, SLA timers, and auto-escalations.
- Ensure case data privacy where the UI layer is completely untrusted, routing operations through native validation layers.
- Establish feature parity with Zoho HRMS's custom SLA rules, auto-assignment, multi-channel conversations, and feedback loops across desktop, web, and mobile surfaces.

## Constraints
- **Asymmetric Validation:** Case text and logs must be processed via asymmetric validation layers to prevent neighboring workstation profiles from querying the database.
- **Zero-Trust Access:** Standard worker threads are creator-only access. Only users holding `AUDIT_GRIEVANCE` privilege mask may bypass this.
- **Metadata Anonymization:** Anonymous submissions must completely scrub metadata references, replacing them with scrambled hashes while keeping the communication thread intact.
- **IPC Boundaries:** Subject and comment inputs must be fully sanitized at the IPC boundary before storage to defend against injection attacks.
- **G5 Anti-IDOR check:** All grievance views must be self-only or agent-only. Creating tickets requires `HelpdeskClearance::FILE_TICKET` (G5 verification) and resolving requires `RESOLVE_TICKET` (G5 verification).
- **G7 Audit Trail:** All write/transition transactions must be written to the G7 audit ledger.
- **Secure Runtime Secrets:** System API credentials and keys must be processed exclusively inside the Rust core, loaded via environment variables, and never exposed to the frontend layers.

## Success Criteria
- Split-view dashboard queue and thread views render dynamically and type-safely.
- Tickets categorize correctly (`Payroll`, `Benefits`, `Grievance`, `IT_Support`) and track priority (`Low`, `Medium`, `High`).
- The background monitoring SLA loop correctly detects expired response windows and auto-escalates unresolved items.
- Offline mutations queue securely in a local database and synchronize automatically with the Sync Hub upon network restoration, resolving conflicts seamlessly.

## Task
Implement the HR Case Management & Helpdesk System module, establishing a zero-knowledge, local-first ticketing architecture. The system must support secure grievance filing, anonymous submissions, SLA tracking, and dynamic multi-surface state synchronization.

## Steps
1. **Define Schema & Structs:** Build the structural Rust schema tracking incident entities (`TicketRecord`) and comments (`CommentNode`), featuring category enumerations, dynamic priority flags, and anonymous submission support (hash obfuscation).
2. **Implement Asymmetric Routing Middleware:** Write the entry generation command handler `submit_helpdesk_ticket` in the Rust core, implementing strict creator-only / `AUDIT_GRIEVANCE` read-write permissions.
3. **Add Input Sanitization:** Implement a sanitation function at the execution boundary to strip HTML and scripts from incoming subject or comment strings.
4. **Set Up SLA Monitoring & Escalation:** Program a native background monitoring thread to evaluate open tickets against SLAs and auto-escalate breached items to higher-tier managers.
5. **Develop TSX Split-View Dashboard:** Create a split-view layout in TSX for the master queue and conversation thread, using automated compiler bindings (like specta/ts-rs) to ensure complete type safety.
6. **Establish Sandboxed SQLite Storage:** Store local records in an encrypted SQLite database, sandboxed via runtime-derived key matrices.
7. **Integrate Multi-Surface State Sync:** Build and configure the synchronization pipeline to reconcile local offline queues with the online database.

## Rules
- **Access Control:** Enforce permission checks strictly. Baseline workers can only access tickets where `creator_id` matches their verified identity. Allow overrides only if user is authorized with `AUDIT_GRIEVANCE` bitmask.
- **Bitmask Enforcement:** Use `HelpdeskClearance::FILE_TICKET` (0b00000001) for opening/replying to tickets, `HelpdeskClearance::ASSIGN_AGENT` (0b00000010) for triaging, `HelpdeskClearance::RESOLVE_TICKET` (0b00000100) for closing tickets, and `HelpdeskClearance::AUDIT_GRIEVANCE` (0b00001000) for viewing anonymous/sensitive records.
- **Sanitization:** Strip HTML tags, script tags, SQL injection payloads, and command injection characters from all user-submitted subject and comments fields at the IPC boundary.
- **Encryption:** Grievances and comment threads must remain encrypted at rest using runtime-derived encryption keys.
- **Sync Integrity:** Offline synchronization must route updates through G1-G7 firewall gates. High-priority SLAs must not be bypassed or falsified by manipulating client-side clocks.

## Information
HR helpdesk tickets contain highly confidential case data (e.g., harassment reports, salary disputes, or medical disclosures). The UI webview is treated as completely public and untrusted. To ensure privacy, ticket text and discussion logs are processed via asymmetric validation layers, preventing unauthorized database querying by neighboring employee workstation profiles.

### Architectural Diagram Strategy
```
TSX split-view queue + case threads
   └── [IPC Firewall Gates (G1-G7)]
         └── Rust Command: submit_helpdesk_ticket + asymmetric read rules + native SLA loop
               └── Encrypted Sandboxed SQLite Case Store
```

### Architectural Bitmask Definitions
- `HelpdeskClearance::FILE_TICKET      = 0b00000001` (Base employee privilege to open an issue or reply to their own tickets)
- `HelpdeskClearance::ASSIGN_AGENT     = 0b00000010` (Team lead capacity to triage incoming issues to specific HR agents)
- `HelpdeskClearance::RESOLVE_TICKET    = 0b00000100` (Assigned agent capability to close cases and set official resolution logs)
- `HelpdeskClearance::AUDIT_GRIEVANCE   = 0b00001000` (Executive HRAdmin privilege to inspect restricted or anonymous entries)

<Image src="image_agent_tag_4767990210249902065" alt="Enterprise helpdesk operations dashboard displaying ticket volumes, response metrics, and case tracking updates" caption="HR Ops Case Tracking Interface Strategy" />

## Output
- `src-tauri/src/modules/helpdesk.rs`: Rust native module containing the `TicketRecord` schema, `CommentNode` struct, SLA monitoring logic, and `submit_helpdesk_ticket` command.
- `src/modules/helpdesk/`: TSX split-view incident queue and case thread UI components.
- `src/types/helpdesk.ts`: Auto-generated TypeScript types matching Rust schemas.
- SQLite schema tables for local tickets, comments, and pending synchronization queue logs.

## Backend, Frontend Sync Live Desktop, Mobile and Web
The synchronization architecture reconciles local offline interactions on Desktop, Mobile, and Web surfaces with the online central database (Sync Hub) via the following layers:

### 1. Local Offline Queues
- **Tauri Desktop:** Implements an offline queue inside the native `rusqlite` database (with SQLCipher encryption). Pending mutations (e.g. ticket creation, comments, status changes) are serialized to a local `sync_queue` table if the network pool is unreachable.
- **Web & Mobile (WebAssembly / SQLite Wasm):** Implements an IndexedDB-backed SQLite Wasm instance storing pending mutations in a local queue.
- **FIFO Sync Worker:** A background service monitors network state. Upon reconnection, it flushes the local queue in chronological order, using exponential backoff on network failures.

### 2. Bearer Authentication & Payload Integrity
- **JWT Authentication:** Every transaction synchronized with the central Hub carries an Authorization header with a verified JWT Bearer Token.
- **Signature Integrity:** Synchronization requests include high-entropy request payloads signed with a local client-derived key. The backend validates the signature before committing the payload to prevent tampering.

### 3. Conflict Resolution Strategy
- **Chronological Sequencing:** Ticket comments are appended sequentially based on the server-received timestamp. Client-side clocks are ignored to prevent time-tampering.
- **Priority-Based Merging:** If a ticket is concurrently modified (e.g., an agent marks it resolved on the Hub while a user posts an offline comment on a mobile device), the server applies priority merging:
  - Agent status changes (e.g. resolution) take precedence over user status changes.
  - Discussion threads are merged using Last-Write-Wins (LWW) rules for specific properties, but comments are never deleted or overwritten; they are always safely appended.

### 4. AEGIS Firewall Gate Validations (G1-G7)
Synchronization transactions are subjected to client-side and server-side AEGIS firewall gates:
- **G1 (Rate Limiting/DDoS Defense):** Sync attempts are rate-limited per workspace/identity.
- **G2 (Payload Validation):** Schema structure checks ensure matching fields and prevent malformed sync packets.
- **G3 (Authentication):** Active session and Bearer token check.
- **G4 (Clearance Validation):** Re-verify bitmasks (`HelpdeskClearance::FILE_TICKET`, `HelpdeskClearance::RESOLVE_TICKET`, or `HelpdeskClearance::AUDIT_GRIEVANCE`) at the server boundary.
- **G5 (Object Reference IDOR Protection):** Ensures that the calling identifier owns the ticket, is the assigned agent, or has `AUDIT_GRIEVANCE` clearance.
- **G6 (Sanitization Gate):** Re-runs content sanitizers on the synchronized text fields to filter malicious scripts or injection patterns.
- **G7 (Immutable Audit Ledger):** Commits a cryptographic hash of the sync event block into the append-only ledger for tampering detection.

### 5. Server-Sent Events (SSE) Channels & Network Pools
- **Live Sync Channel:** When online, clients establish a long-lived SSE connection with the Sync Hub to receive real-time ticket updates, chat events, and SLA warnings.
- **Event Filtering:** The Hub filters outgoing SSE events per client, ensuring no PII or tickets leak to unauthorized agents.
- **Reconnection Pool:** Connective networks use connection pools with automatic retry mechanisms, restoring the SSE channel seamlessly when switching between mobile cells, Wi-Fi, and offline states.