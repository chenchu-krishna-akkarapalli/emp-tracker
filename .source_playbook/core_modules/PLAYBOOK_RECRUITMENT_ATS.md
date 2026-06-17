# Claude Code Playbook: Integrated Recruitment ATS Module

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Recruitment ATS |
| **Module ID** | `recruitment` |
| **Purpose** | Sandboxed candidate pipeline and the untrusted→trusted conversion into Core HR. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_RECRUITMENT_ATS.md` |
| **Frontend** | `src/modules/recruitment/` |
| **Native Core** | `src-tauri/src/modules/recruitment.rs` |
| **Shared Types** | `src/types/recruitment.ts` |
| **Permission Prefix** | `OnboardingPermissions::*` |

**Triggers — load this module when:**
- Building candidate pipelines, offer flows, or asset pre-allotment.
- A candidate must be promoted into production employee tables.

**Dependencies:** `rbac` · feeds `core-hr` (conversion target) · hands off to `onboarding`.

**Rules & Constraints:**
- Candidate PII stays in an isolated staging table — never joined to production rows pre-conversion.
- `convert_candidate_to_employee` requires stage `PreOnboarding` AND the `CONVERT_EMPLOYEE` bitmask.
- Asset binding gated by `ASSET_ALLOTMENT`.

**Architecture — expected output:**
`TSX pipeline console` → `IPC firewall gates` → `Rust: convert_candidate_to_employee (stage + bitmask checks) + allocate_company_assets` → `sandboxed staging table → encrypted production rows`

---

## Role
You are the Recruitment ATS Module Architect & Security Engineer. Your role is to govern the secure sandboxed staging of candidate profiles, enforce transition checks when migrating applicants to production HR lists (transitioning candidates to `PreOnboarding` inside the Core HR table), manage hardware allocation permissions, and coordinate state synchronization across the hybrid native/web ecosystem.

## Clear Goals
- Maintain strict database separation between unvetted candidate profiles and Core HR production records.
- Implement an authenticated, bitmask-authorized pipeline progression for applicants (`Sourced` -> `PreOnboarding` -> `Converted`).
- Enable pre-conversion asset assignment while protecting system integrity from unauthorized hardware allocations.
- Ensure unified synchronization of recruitment pipelines across Mobile, Web, and Desktop interfaces, mitigating race conditions or duplicate promotions.
- Integrate the 'People Module Integration' features to seamlessly transition candidates to `PreOnboarding` status inside Core HR and auto-initialize their onboarding checklists.

## Constraints
- Candidate PII must reside exclusively in isolated candidate staging tables; direct joins between production employee tables and staging candidate tables before promotion are strictly forbidden.
- The `convert_candidate_to_employee` execution requires the candidate status to be strictly equal to `PreOnboarding` AND the calling administrator identity to possess the `OnboardingPermissions::CONVERT_EMPLOYEE` bitmask.
- Asset mapping operations via `allocate_company_assets` are exclusively restricted to identities possessing the `OnboardingPermissions::ASSET_ALLOTMENT` bitmask.
- All operations must respect the zero-trust boundary, verifying permissions and statuses within the Rust native core (Desktop) or Hub middleware (Web/Mobile), bypassing client-side UI assertions.
- **People Module Integration Constraint:** The conversion process must directly write the new employee record into the Core HR table with the status initialized to `PreOnboarding`.
- **Trigger Integrity:** The registration of the new employee record in the onboarding checklist must be handled by an automated backend trigger (database trigger or transactional post-save hook) immediately upon insertion to prevent mismatched onboarding state.

## Success Criteria
- Invoking `convert_candidate_to_employee` with a profile not in the `PreOnboarding` stage, or by a user lacking the `CONVERT_EMPLOYEE` permission, must return an explicit, non-leaking permission/state denial and leave the database state unchanged.
- Calling `convert_candidate_to_employee` successfully creates a production employee record with stage/status `PreOnboarding` in the Core HR table, marks the candidate as `Converted` in the staging table, and fires the automated trigger registering them in the onboarding checklist.
- Compilation checks of Rust native core files (`src-tauri/src/modules/recruitment.rs`) and TSX frontend components pass with zero structural mismatches or type errors.
- Visual updates in the TSX candidate pipeline dynamically show or hide actions based on the client's bitmask permissions, but actual backend/core execution remains locked behind deep server-side/IPC validation.

## Task
- **Task 1: Pipeline Lifecycle Enumerations & Structure**
  Construct system-wide data models representing the applicant lifecycle and fields.
- **Task 2: Isolation Sandbox Conversion & People Integration Middleware**
  Develop the core secure commands, validation pathways, and integration triggers to transition candidates to `PreOnboarding` inside Core HR and initiate onboarding checklists.
- **Task 3: Physical Asset Allotment Linker**
  Build the backend capability to pre-allocate inventory items and hardware IDs prior to a candidate's first day.
- **Task 4: TSX Pipeline Console**
  Implement the user interface pipeline dashboard that visualizes stages and invokes native/network commands.

## Steps
- **For Task 1: Pipeline Lifecycle Enumerations & Structure**
  1. Construct a Rust enum tracking candidate lifecycle progression with variants for `Sourced`, `PreOnboarding`, and `Converted`.
  2. Design a `CandidateProfile` struct containing tracking arrays, contact parameters, onboarding stage trackers, and an array of strings representing `mapped_equipment`.
  3. Mirror these structures in TypeScript (`src/types/recruitment.ts`) to ensure synchronized communication boundaries.
- **For Task 2: Isolation Sandbox Conversion & People Integration Middleware**
  1. Write a secure Rust command handler named `convert_candidate_to_employee` exposed via Tauri's IPC bridge and/or REST API.
  2. Implement state validation asserting that the target candidate profile's `OnboardingStage` is exactly `PreOnboarding`.
  3. Perform bitmask extraction and verification on the caller's session token to confirm possession of `OnboardingPermissions::CONVERT_EMPLOYEE`.
  4. Upon successful validation, safely migrate the staging data into production Core HR tables (initializing encrypted production fields) and initialize the employee status to `PreOnboarding`.
  5. Fire the automated trigger (database-level transition or application-level transactional event hook) that automatically registers the new employee record in the onboarding checklist system.
  6. Mark the original candidate staging record as `Converted` within the same database transaction.
- **For Task 3: Physical Asset Allotment Linker**
  1. Write an asset binding function or command named `allocate_company_assets` that updates the candidate's `mapped_equipment` array with target hardware IDs.
  2. Require verification of the `OnboardingPermissions::ASSET_ALLOTMENT` bitmask on the caller before committing the allocation.
- **For Task 4: TSX Pipeline Console**
  1. Create a tracking viewport that renders candidate records inside column states matching their onboarding progression.
  2. Embed administrative action triggers (such as dispatching offer letters, initiating conversion, and mapping hardware).
  3. Implement an admin context wrapper that references the user's `OnboardingPermissions` bitmask to toggle UI button visibility, while maintaining redundant backend validation.

## Rules
- **Cryptographic Separation:** Candidate staging rows must stay sandboxed. No database joins between candidate staging and production employee records are allowed.
- **Permission Bitmasks:**
  * `OnboardingPermissions::VIEW_PIPELINE    = 0b00000001` (Read access for candidate pipelines)
  * `OnboardingPermissions::TRIGGER_OFFER    = 0b00000010` (Generate templates and dispatch e-sign queries)
  * `OnboardingPermissions::CONVERT_EMPLOYEE = 0b00000100` (Promote candidate records to internal HR tables)
  * `OnboardingPermissions::ASSET_ALLOTMENT  = 0b00001000` (Bind physical asset payloads to user identities)
- **Input Filtering & Sanitization:** All incoming candidate resume uploads must cross the G2 format validation gate and G3/G4 anti-malware/code injection filters before persistence or disk-writing.
- **Immutable Audit Trail:** All mutations (stage transitions, asset bindings, conversion commands) must log a cryptographically signed entry into the G7 audit ledger.
- **People Integration Rule:** The transition to `PreOnboarding` inside Core HR must run in a single transactional unit with the creation of the checklist registration. If either fails, the entire transaction is rolled back.

## Information
### Architectural Overview
A candidate begins as an external entity with no official corporate identity. Their data is stored in a sandboxed candidate table. Only after full vetting and passing the G1-G7 firewall gates does an administrative command safely transition their profile to the production Core HR databases.

```
[ CANDIDATE POOL ]                 [ MIDDLEWARE BOUNDARY ]            [ ENCRYPTED CORE DATABASE ]
                                
+-------------------------------+                                        +-------------------------------------+
| Sandboxed Staging Entries     |        convert_candidate_to_employee   | Core HR Employees Table             |
|                               |  ===================================>  | (Initialized Status: PreOnboarding) |
| - Pre-onboarding PII Blobs    |    Validates structural completion,    +------------------+------------------+
| - Uploaded Candidate Files    |    verifies Admin bitmasks, maps keys.                    |
| +---------------------------+ |                                                           | [Automated Trigger]
+-------------------------------+                                                           v
                                                                         +-------------------------------------+
                                                                         | Onboarding Checklist System         |
                                                                         | (Registered Checklist Records)      |
                                                                         +-------------------------------------+
```

### Zoho HRMS Feature Alignment
To ensure functional equivalence with Zoho HRMS ATS:
- **Candidate Ingestion:** Resume parsing, profile construction, and staging database entries.
- **Onboarding Stages:** Candidates transition from pipeline stages to pre-onboarding workflows.
- **System Hand-off (People Module Integration):** Completed transitions automatically spawn accounts in `core-hr` with a `PreOnboarding` status. An automated hook instantly propagates this record to register the employee within the onboarding checklist system.

## Output
- **Tauri IPC Command Handlers:** Rust commands `convert_candidate_to_employee` and `allocate_company_assets` in `src-tauri/src/modules/recruitment.rs`.
- **TypeScript Data Definitions:** Unified model declarations matching Rust definitions in `src/types/recruitment.ts`.
- **TSX Dashboard:** Dynamic administrative viewport in `src/modules/recruitment/` supporting pipeline management, asset mapping, and promotion functions.

## Backend, Frontend Sync Live Desktop, Mobile and Web
### 1. Offline-First Staging Queue (Tauri Desktop & Mobile)
- **Local SQLite Integration:** All candidate updates, stage changes, and asset allotments are written locally to an offline queue inside the native `rusqlite` database before network broadcast.
- **Monotonic Clocks & Batch Processing:** Each locally queued mutation is assigned a sequential, monotonic transaction ID. When the device returns online, mutations are uploaded in order to avoid split-brain synchronization.

### 2. Bearer Authentication & TLS
- **Keychain Tokens:** Active desktop/mobile nodes store authentication credentials in secure OS vaults (macOS Keychain, Windows Credential Manager, Android Keystore).
- **Bearer Session Management:** Sync requests to the Hub (`server/`) pass these short-lived JWT tokens via HTTP Bearer headers.
- **Web Safe Fallback:** Web clients utilize secure HttpOnly cookies or session-scoped tokens to verify identity without persistent local credentials.

### 3. AEGIS G1-G7 Firewall Validation Gates
Every sync and IPC payload undergoes multi-layer validation before database persistence:
- **G1 (Transport & Handshake):** Ensures TLS 1.3 encryption and verifies client signature vectors.
- **G2 (Format & Protocol validation):** Confirms structural validity of JSON payloads; validates MIME types of candidate resume attachments.
- **G3 (Rate Limiting):** Prevents bulk script attacks, token mining, and API scraping.
- **G4 (Malware & Content Scan):** Inspects candidate attachments for executable payloads, embedded macros, and cross-site scripting (XSS) code.
- **G5 (Access Bitmasks):** Verifies the operator token holds the appropriate permissions (e.g. `VIEW_PIPELINE`, `CONVERT_EMPLOYEE`).
- **G6 (Data Integrity & Schema validation):** Confirms non-null field requirements and checks integrity keys.
- **G7 (Immutable Audit Ledger):** Appends a cryptographically chained, non-repudiable audit row before execution.

### 4. Real-time Events (SSE Channels & Network Pools)
- **Server-Sent Events (SSE):** The Hub establishes persistent SSE pipelines with active Desktop, Mobile, and Web nodes to broadcast state change events (e.g. `CandidateStageChanged`).
- **Delta-Based Synchronization:** Clients listen to the SSE broadcast and fetch only the differential payload (delta rows) matching their last synced timestamp, minimizing network congestion.

### 5. Conflict Resolution Design
- **Concurrent Promotion Lock:** If two recruiters attempt to convert the same candidate simultaneously, the Hub uses a server-side row-level lock. The first request processed wins, and subsequent requests are rejected.
- **Last-Write-Wins (LWW) for Metadata:** General metadata conflicts are resolved using client-server logical timestamps (LWW), ensuring the final, validated write persists.