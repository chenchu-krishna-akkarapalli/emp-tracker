# Claude Code Playbook: Local-First HR Workflow Automation Engine

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.
> ⚠️ Canonical file — `PLAYBOOK_HR_AUTOMATION.md` is a duplicate of this playbook.

| Field | Detail |
|---|---|
| **Module Name** | HR Workflow Automation Engine |
| **Module ID** | `workflow-automation` |
| **Purpose** | Rule engine for triggers, conditions, field mutations, cross-module checklists, and signed webhooks ("Cadence" layer of the AIOS). |
| **Playbook** | `.source_playbook/core_modules/HR_Workflow_Automation_Engine.md` |
| **Frontend** | `src/modules/workflow-automation/` |
| **Native Core** | `src-tauri/src/modules/workflow_automation.rs` |
| **Shared Types** | `src/types/workflow-automation.ts` |
| **Permission Prefix** | `AutoClearance::*` |

**Triggers — load this module when:**
- Building any "when X happens, do Y" behavior, scheduled job, or approval chain.
- Another module needs automated field updates or checklist generation (onboarding/exit consume this).

**Dependencies:** `rbac` · `core-hr` (field targets) · consumed by `onboarding`, `exit-offboarding`, `helpdesk` (SLA escalations).

---

## Role
This playbook provides the system architecture for a local-first, zero-trust HR Workflow Automation Engine, which functions as the central "Cadence" layer of the AIOS. It governs structural workflow rules, conditional logic triggers, multi-level sequential approvals, field value updates, cross-module checklists, and secure transactional webhooks. The developer team must maintain this module under a strict zero-trust boundary, ensuring all validation, criteria evaluation, checklist cascades, and outbound webhooks are compiled, run, and signed exclusively in the native Rust core, safeguarding PII and preventing client-side memory injection.

## Clear Goals
1. Establish zero-trust workflow automation with Zoho-grade functional parity (governing alerts, tasks, field updates, and webhooks).
2. Protect workflow execution from client-side tampering by confining evaluation and status modification triggers strictly to the native Rust layer.
3. Manage offline-first cross-module checklists and state changes, reconcilable with the central sync hub.
4. Deliver cryptographically signed outbound webhooks that verify source workstation authenticity.

## Constraints
1. **Trigger & Criteria Execution Constraint:** Trigger evaluation and conditional logic must run only in Rust—never schedule or evaluate conditions from the frontend webview.
2. **Workstation Signature Constraint:** Outbound webhooks must be signed with workstation-specific cryptographic keys and use scoped credentials. An LLM prompt is never a substitute for a permission check.
3. **Bypass Rules Constraint:** Batch updates invoking the `BYPASS_AUTOMATION` bitflag must still write immutable audit entries to detect tampering.
4. **Firewall Access Gates Constraint:** Rules and triggers can only be modified by identities holding the `AutoClearance::CONFIGURE_RULES` bitmask, enforced at the G5 (Authz) firewall gate. Payload validation must pass G3/G4 injection and pattern sanitization.
5. **PII and Database Separation:** Workflow logs and metadata must be stored in the local SQLite database. PII fields must not leave the local database unencrypted, and aggregate reports must enforce an anonymity floor (cohort >= 5).

## Success Criteria
1. Construct a structured Rust schema for automation criteria (`WorkflowRule`) tracking distinct event parameters (`OnCreate`, `OnEdit`, `OnDelete`, `OnSchedule`).
2. Build an evaluation parser engine (`CriteriaEvaluator`) to process multi-level logical evaluations (`AND` / `OR` conditional blocks) against active form fields.
3. Program a secure mutator function (`execute_field_value_update`) in Rust that safely applies automated value assignments (e.g. status changes, clearance level upgrades) when conditions are met.
4. Ensure that attempting to inject raw updates from the frontend to bypass filters triggers an automatic terminal security block in the core thread.
5. Build an administrative task allocation engine tracking specific action requirements (`ChecklistItemNode`) containing properties for unique identifiers, assignee parameters, and hard completion target dates.
6. Program a cascading dependency validation function inside the native core layer to automatically generate secondary checklists once primary task chains reach a finalized status. Ensure child tasks remain locked in a disabled state until all parent dependencies register a completed verification flag.
7. Build a rules dashboard workspace in TSX containing a drag-and-drop rule builder, checklist matrix, and config panels.
8. Store all automation schemas, execution histories, and failed run records safely within a local encrypted SQLite data layer using clear transaction fields.

## Task
1. **Micro-Component A - Custom Rule Schema & Conditional Parsing**: Define rules schemas, implement evaluation parsers, and apply RBAC checks.
2. **Micro-Component B - Transactional Field Update Middleware**: Construct the field mutator module in Rust, intercepting mutations and logging immutable audit ledger entries.
3. **Micro-Component C - Multi-Module Cross-Checklist Engine**: Develop cascading task chains, lock child items, and process dependencies.
4. **Micro-Component D - Cryptographic Webhook Delivery & UI Layout (TSX)**: Implement the UI dashboard rule composer, sign outbound payloads in Rust, and write transaction records in SQLite.

## Steps
### Micro-Component A: Custom Rule Schema & Conditional Parsing
1. Construct a structured Rust schema for automation criteria (`WorkflowRule`) tracking distinct event parameters (`OnCreate`, `OnEdit`, `OnDelete`, `OnSchedule`).
2. Build an evaluation parser engine (`CriteriaEvaluator`) to process multi-level logical evaluations (`AND` / `OR` conditional blocks) against active form fields.
3. Enforce strict access checking to block rule editing or lifecycle updates unless the active profile holds the `CONFIGURE_RULES` token.

### Micro-Component B: Transactional Field Update Middleware
1. Program a secure mutator function called `execute_field_value_update` within the Rust native layer.
2. Configure the interceptor to safely apply automated value assignments (such as swapping employee statuses or upgrading clearance levels) when conditions are met.
3. Force immutable tracking entry generation into localized database rows for every automated mutation to keep system change histories transparent.

### Micro-Component C: Multi-Module Cross-Checklist Engine
1. Build an administrative task allocation engine tracking specific action requirements (`ChecklistItemNode`) containing properties for unique identifiers, assignee parameters, and hard completion target dates.
2. Program a cascading dependency validation function inside the native core layer to automatically generate secondary checklists once primary task chains reach a finalized status.

### Micro-Component D: Cryptographic Webhook Delivery & UI Layout (TSX)
1. Build a clean rules dashboard workspace in the TSX layer containing a drag-and-drop trigger builder, an active automation checklist matrix tracker, and an administration configuration panel.
2. Write a secure outbound event processor in Rust to serialize active data vectors, sign the payloads with local workstation cryptographic keys, and dispatch them as webhooks to external integrations.
3. Store all automation schemas, execution histories, and failed run records safely within a local encrypted SQLite data layer using clear transaction fields.

## Rules
1. **Clearance Bitmasks:** Standardize all role-based authorization checks using the following bitflags:
   - `AutoClearance::VIEW_WORKFLOWS     = 0b00000001` (Base supervisor access to review active automation criteria and task queues)
   - `AutoClearance::TRIGGER_MANUAL     = 0b00000002` (Manager authority to execute on-demand workflow routines outside of scheduled intervals)
   - `AutoClearance::CONFIGURE_RULES     = 0b00000004` (HR Administrator privilege to construct, alter, or disable business validation criteria rules)
   - `AutoClearance::BYPASS_AUTOMATION   = 0b00001000` (System Administrator privilege to run batch data updates without triggering background events)
2. **Security & Validation Rules:**
   - Any validation or configuration updates must cross native Rust middleware gates via the IPC bridge.
   - PII fields must never leave the local database unencrypted.
   - Fail Closed: any logic or execution error must terminate the workflow process.

## Information
### Visual Flow Layout
```
[ .TSX WORKFLOW BUILDER ]              [ EVENT DISPATCH BRIDGE ]             [ NATIVE RUST ACTION MATRICES ]

+------------------------------------+                                      +------------------------------------+
| Visual Rule Setup Dashboard        |                                      | Stateful Automation Middleware     |
|                                    |    JSON Serialized Workflow Event    |                                    |
| - Trigger Condition Selectors      | ==================================>  | 1. Parses Deterministic Logic      |
| - Field Target Update Maps         |                                      | 2. Evaluates Validation Bitmasks   |
| - Checklist Assignment Progress UI |                                      | 3. Triggers Local & Webhook Events |
+------------------------------------+                                      +------------------------------------+
                                      +------------------------------------+
```

### Integrated Micro-Components Map
The workflow automation infrastructure is segmented into four core micro-components for modular implementation:

+--------------------------------------------------------------------------------------------------------+
|                                      Agentic Execution Stack                                           |
|                                                                                                        |
|  [Micro-Component A: Rule Engine]       ===> Parses conditional schemas based on Triggers, Criteria, Actions|
|  [Micro-Component B: Field Mutator]     ===> Processes structural data changes across internal forms         |
|  [Micro-Component C: Checklist System]  ===> Generates and monitors mandatory multi-module task chains |
|  [Micro-Component D: Webhook Outbound]  ===> Packages signed payloads to external platforms via systems  |
+--------------------------------------------------------------------------------------------------------+

## Output
1. **Interactive Workflow Builder Dashboard (TSX):** Rule composer views inside `src/modules/workflow-automation/`.
2. **Native Workflow Core (`src-tauri/src/modules/workflow_automation.rs`):** The Rust module evaluating rule criteria, processing checklist state, and executing target field mutations.
3. **Database Schema definition:** SQLite tables in the native core for storing rules, audit trails, and checklist state nodes.
4. **Outbound Dispatch logs:** SQLite ledger recording cryptographically signed payloads sent to external endpoints.
5. **Shared TypeScript types (`src/types/workflow-automation.ts`):** Interface schemas reflecting `WorkflowRule` and `ChecklistItemNode`.

## Backend, Frontend Sync Live Desktop, Mobile and Web
1. **Offline-First SQLite Queue (`rusqlite`):**
   - The Tauri desktop client and mobile platforms utilize a local SQLite database (via `rusqlite` on desktop / custom local database adapter on mobile).
   - If a client is offline when rule updates, manual triggers, or checklist actions occur, mutations are placed in an append-only outbound sync queue table (`sync_outbound_queue`).
   - Mutations are serialized as cryptographic transaction hashes linked in a hash-chain.
2. **Bearer Token Synchronization:**
   - On network recovery, the client initiates synchronization with the central Rust Axum server hub (`server/`).
   - The sync session is authorized using a JWT Bearer token obtained through workstation-bound credentials at the identity gate.
3. **AEGIS Firewall Validation Gates (G1-G7):**
   - Every sync payload must pass through the AEGIS firewall middleware gates (both client-side and server-side):
     - **G1 (Identity):** Authenticates the session, binding it to the workstation fingerprint (fingerprint validation).
     - **G2 (Envelope):** Verifies the envelope signature, monotonic nonce, and HMAC over the transaction payload to prevent replay attacks.
     - **G3/G4 (Sanitization & Injection):** Validates SQL injection containment and ensures rule filters do not bypass security constraints.
     - **G5 (Authorization):** Checks the caller's bitmask permissions (e.g. `AutoClearance::CONFIGURE_RULES` or `AutoClearance::TRIGGER_MANUAL`).
     - **G6 (Resource Limit):** Caps payloads and prevents resource exhaustion.
     - **G7 (Egress):** Redacts PII and sanitizes downstream storage inputs.
4. **Conflict Resolution & Monotonicity:**
   - To resolve synchronization conflicts (e.g., when the same checklist is edited on desktop and mobile while offline):
     - The hub utilizes conflict resolution logic based on state hash tracking.
     - Sequence ordering enforces temporal monotonicity to prevent replay attacks or "clock-manipulation" attempts (such as retroactive edits to checktimes or checklist node compliance).
     - If a conflict cannot be resolved automatically, the last cryptographically signed state that matches the server hash-chain is accepted, and any rejected mutations are logged to the audit queue for human review.
5. **SSE Channel & Network Pool Monitoring:**
   - Server-Sent Events (SSE) connections are established by active clients to receive live updates of rule definitions, approval requests, and checklist updates.
   - A client connection pool monitors network latency. In the event of connection drops, the client falls back to polling intervals and immediately switches back to the SSE stream upon reconnection, fetching missing mutations via the sync hub's delta endpoints.