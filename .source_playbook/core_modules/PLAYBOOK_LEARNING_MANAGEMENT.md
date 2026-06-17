# Claude Code Playbook: Local-First Learning Management System (LMS) Engine

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Learning Management System (LMS) |
| **Module ID** | `lms` |
| **Purpose** | Course authoring, locked learning paths, native-timed assessments, and skill-profile promotion. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_LEARNING_MANAGEMENT.md` |
| **Frontend** | `src/modules/lms/` |
| **Native Core** | `src-tauri/src/modules/lms.rs` |
| **Shared Types** | `src/types/lms.ts` |
| **Permission Prefix** | `LmsClearance::*` |

**Triggers — load this module when:**
- Building courses, learning paths, assessments, SCORM ingestion, or completion automation.
- `performance` consumes skill records, or `onboarding` assigns mandatory training plans.

**Dependencies:** `rbac` · `core-hr` (profile skills) · feeds `performance` (skill matrix) · consumed by `onboarding`.

**Rules & Constraints:**
- Exam timers are native monotonic loops — frontend countdowns are cosmetic; expiry forces submission.
- Grades save only via `evaluate_assessment_submission`; manual frontend grade inputs are rejected.
- Profile promotions (skills/designation) require `APPROVE_OUTCOMES`.

**Architecture — expected output:**
`TSX course player + admin studio` → `IPC firewall gates` → `Rust: verify_lesson_accessibility + native exam tickers + promotion router` → `encrypted SQLite verified grade store`

---

## Role
The platform architect and full-stack implementation team for the Learning Management System (`lms`) module. This role entails establishing a secure, local-first zero-trust course engine, timed modular assessments with native tickers, path lock engines, and automated skill-profile promotion completion outcomes synchronized across Tauri Desktop, Mobile, and Web surfaces.

## Clear Goals
- Build a zero-trust, local-first Learning Management System (LMS) engine.
- Establish structured course templates supporting multi-modal formats (Self-Paced, Blended, E-Material) with participant capacity constraint parameters.
- Combine separate courses into single multi-tier paths (`LearningPlan`) and enforce sequencing progress.
- Run secure timed modular assessments using monotonic native loops and verify grades before storage.
- Automate employee profile promotions (skills, designations, departments) upon completion, protected by strict authorization bitmasks.
- Ensure high-fidelity synchronization of learning progress, course metadata, and assessment state across Tauri Desktop, Web, and Mobile.

## Constraints
- Exam timers must run as native monotonic loops inside the Rust Core layer; frontend countdowns are cosmetic, and timer expiry forces automatic assessment submission.
- Grades must only save via native execution of `evaluate_assessment_submission`; manual frontend grade inputs are rejected.
- Profile promotions (skills/designation/department changes) require the caller to possess the `APPROVE_OUTCOMES` clearance.
- Course creation requires `LmsClearance::AUTHOR_COURSE` (G5), enrollment management requires `LmsClearance::NOMINATE_MODERATE` (G5), and final certifications/promotions require `LmsClearance::APPROVE_OUTCOMES` (G5).
- All transactions must be verified by the AEGIS native firewall gates and recorded in the G7 audit ledger.

## Success Criteria
- Compiling course node structures in Rust with correct support for `SelfPaced`, `Blended`, and `EMaterial` profiles.
- Validated sequencing helper utility that aggregates courses into multi-tier paths (`LearningPlan`).
- Native progress tracking log file manager that maps member progress without relying on frontend telemetry counters.
- Monotonic assessment timers that force exam submission reliably on expiration.
- Grade scoring validation that saves scores securely to the local encrypted SQLite DB.
- Course player and catalog UI built in TSX showing enrollment player, calendar layout, and moderation workspaces.
- Seamless multi-device sync, enabling offline course consumption and tracking signed progress log re-syncs.

## Task
- **Task 1: Micro-Component A - Curriculum Matrix & Format Configuration**
  Construct a structured Rust schema for course definitions (`CourseNode`) tracking distinct learning profiles (`SelfPaced`, `Blended`, `EMaterial`). For `Blended` course types, configure batch capacity constraint arrays containing parameters for hard maximum and minimum participant limitations. Program a sub-component matrix (`ModuleNode`) to hold structural course content records (`Files`, `ExternalLinks`, `SCORMPackages`, `LiveWebinarSessions`).
- **Task 2: Micro-Component B - Structural Path Lock Engine Middleware**
  Build a sequencing helper utility inside the Rust native layer to combine separate courses into single multi-tier paths (`LearningPlan`). Program an access validation check named `verify_lesson_accessibility` to prevent a worker from opening a lesson path if a preceding element marked as `Mandatory` or `Locked` remains incomplete. Establish a background activity tracker inside the core layer to map historical log files, tracking member progress states without trusting front-end telemetry counters.
- **Task 3: Micro-Component C - Secure Assessment Core & Countdown Timers**
  Design a validation command handler named `evaluate_assessment_submission` supporting multiple testing criteria (MCQs, File Uploads, True/False fields). Program an internal monotonic test timer loop inside the native Rust framework to continuously track execution, automatically forcing a test submission state if the configured time limit passes. Enforce strict evaluation passing thresholds, saving verified scores securely in local encrypted SQLite records while rejecting manual frontend grade inputs. Confirm that testing evaluation routines return precise numeric metrics, avoiding validation drifting when processing overlapping text criteria.
- **Task 4: Micro-Component D - Automated Promotion Completion Router & UI (TSX)**
  Build a multi-pane interface dashboard in the TSX layer containing a personalized enrollment player view, a training calendar layout, and an administration moderation workspace. Create an automated task router inside the Rust core to trigger custom completion profiles once a user passes a learning plan. Program a validation step requiring callers to hold the `APPROVE_OUTCOMES` token before automatically updating an employee's system profile parameters (such as Skills, Designation, or Department).

## Steps
1. **Define Course Structures:** Design `CourseNode` models in Rust to track `SelfPaced`, `Blended`, and `EMaterial` types.
2. **Apply Capacity Constraints:** For `Blended` courses, integrate capacity array constraints checking min/max participant limits.
3. **Map Content Modules:** Program `ModuleNode` matrices to handle SCORM, E-materials, and web link references.
4. **Build Path Lock Engine:** Code the `LearningPlan` struct aggregating individual courses.
5. **Implement Accessibility Check:** Write the native `verify_lesson_accessibility` middleware to enforce sequential course progress.
6. **Set up Activity Trackers:** Implement the background progress tracker in Rust mapping completion states to logs rather than frontend telemetry.
7. **Create Submission Handler:** Code the `evaluate_assessment_submission` command to accept files, MCQs, and True/False responses.
8. **Enforce Monotonic Loop:** Implement a robust monotonic clock loop in Rust that tracks exam time and auto-submits on completion.
9. **Secure Grade Storage:** Write validated scores directly to the encrypted SQLite store, rejecting any frontend-injected grades.
10. **Build LMS Dashboard (TSX):** Develop the enrollment player UI, admin moderator dashboard, and training calendar.
11. **Program Promotion Router:** Code the native backend worker that processes skill-profile transitions on learning plan completion.
12. **Enforce Clearance Check:** Implement access checks verifying the `APPROVE_OUTCOMES` token before updating employee records (Skills, Designation, Department).

## Rules
- Direct database or storage writes from the frontend UI are strictly prohibited.
- Exam timers must run exclusively as native monotonic loops inside the Rust Core layer.
- Never trust frontend telemetry counters for course or assessment progress; verify all state transitions server-side.
- Profile promotion queries must verify the caller's possession of the `APPROVE_OUTCOMES` permission bit mask.
- Apply G1-G7 firewall checks to every incoming request at both the native client and central server levels.

## Information
- **Architectural Bitmask Definitions (LmsClearance):**
  * `LmsClearance::ENROLL_CONSUME    = 0b00000001` (Base employee capacity to browse the course catalog, self-enroll, view files, and submit test items)
  * `LmsClearance::NOMINATE_MODERATE = 0b00000002` (Manager or trainer capability to assign mandatory learning plans and review uploaded assignment files)
  * `LmsClearance::AUTHOR_COURSE     = 0b00000004` (Course Administrator authority to design course templates, divide modules, and attach SCORM/E-materials)
  * `LmsClearance::APPROVE_OUTCOMES  = 0b00001000` (Exclusive LMS Administrator privilege to sign off on completion outcome modifications to core profile skills)
- **Visual Overview:**
  ```
  [ .TSX WORKVIEW FRONTEND ]             [ DATA INGESTION HIGHWAY ]            [ CRYPTOGRAPHIC DATA STORE ]
  
  +------------------------------------+                                      +------------------------------------+
  | Course Player & Catalogue UI       |                                      | Native LMS Interceptor Middleware  |
  |                                    |    JSON Struct Transfer Payload      |                                    |
  | - Interactive Assessment Player    | ==================================>  | 1. Enforces Locked Lesson Paths    |
  | - Batch Capacity Enforcer Sliders  |                                      | 2. Processes Native Exam Tickers   |
  | - Blended Live Session Track Views |                                      | 3. Writes Verified Grades to DB    |
  +------------------------------------+                                      +------------------------------------+
  ```
- **Parity with Zoho HRMS:** LMS features align with course paths, compliance tracking, and dynamic skill promotion vectors.

## Output
- **Backend Rust Implementation:** `src-tauri/src/modules/lms.rs`
- **TypeScript Shared Types:** `src/types/lms.ts`
- **Frontend Components:** Course player and admin catalog UI inside `src/modules/lms/`
- **Database Schema:** SQLite local schemas for course progress mapping, grade tracking, and path constraints.

## Backend, Frontend Sync Live Desktop, Mobile and Web
To ensure real-time coordination and functional parity with Zoho HRMS, the `lms` module implements a three-tier sync architecture supporting Tauri Desktop, Mobile, and Web interfaces.

### Offline Queues in rusqlite
- **Local Progress Queues:** Both Desktop (using native `rusqlite`) and Mobile clients maintain an encrypted local queue of lesson progress, assessment attempts, and time-tracking events when disconnected.
- **Payload Structure:** Each transaction/progress entry is serialized as a JSON string, associated with a monotonic sequence ID, and cryptographically signed with the workstation/device's private key before being stored in the local SQLite queue.
- **FIFO Processing:** Once connectivity is restored, the queue is drained sequentially in FIFO order, transmitting signed payloads to the central sync hub.

### Bearer Token Sync
- **Authentication:** All client requests are authenticated using HMAC-SHA256 Bearer tokens issued upon successful authentication.
- **Dynamic Re-issuance:** Tokens are re-issued and updated across all active devices on any security privilege change to eliminate session fixation risks.
- **IPC & WebSocket Transport:** Desktop client transactions utilize secure IPC calls, while Mobile and Web clients leverage WebSocket connections authenticated with the Bearer token.

### Conflict Resolution
- **Timestamp & Clock Monotonicity:** Reconciler utilizes high-resolution temporal tracking and sequence numbers.
- **LWW Strategy:** Last-Write-Wins (LWW) is enforced. For concurrent course progress, the most recent authenticated timestamp is applied, provided the signature is valid. For assessment scores, the highest verified signed attempt is preferred.
- **Clock-Tampering Mitigation:** To prevent clock-manipulation attacks, transaction timestamps must fall within a strict skew window compared to the hub's network time protocol (NTP) clock. Out-of-bounds updates are rejected and flagged for manual resolution.

### G1-G7 Firewall Validation Gates
Every request, whether coming from a desktop IPC command or a remote HTTP/WebSocket hub endpoint, must pass through the AEGIS firewall:
- **G1 (Identity):** Validates Bearer token signature and workstation/session fingerprint.
- **G2 (Envelope):** Confirms monotonic nonces and enforces payload size caps (≤ 256 KB) on course content submission and MCQ answers.
- **G3 (Sanitize):** Applies NFC unicode normalization and null-byte stripping to lesson commentary and submission files.
- **G4 (Injection):** Intercepts SQL, scripts, SCORM path traversals, or file-upload exploits.
- **G5 (Authz):** Checks `LmsClearance` bitmask permissions (e.g., `ENROLL_CONSUME`, `NOMINATE_MODERATE`, `AUTHOR_COURSE`, `APPROVE_OUTCOMES`) and verifies record ownership (anti-IDOR).
- **G6 (Resource):** Applies token-bucket rate limits and prevents integer overflows on monotonic clocks and timer variables.
- **G7 (Egress):** Redacts unreleased assessment questions, signs course certificates, and appends to the immutable audit ledger.

### SSE Channels and Network Pools
- **Live Sync Channel:** Server-Sent Events (SSE) channels push live updates from the Axum sync hub (`server/`) to connected desktop and web clients in real time (e.g., webinar session changes, new assignments).
- **Connection Pools:** The system manages client-side connection pools to reuse HTTP connections. Reconnection attempts are governed by exponential backoff (starting at 1s up to 60s) to avoid server resource exhaustion.