# Claude Code Playbook: Cryptographic & Bitwise RBAC Core Security

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Bitwise RBAC Core Security |
| **Module ID** | `rbac` |
| **Purpose** | Foundation authorization layer — bitmask permission enforcement on every IPC command. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_RBAC_SECURITY.md` |
| **Frontend** | `src/modules/rbac/` (AuthProvider, `GuardedRoute`) |
| **Native Core** | `src-tauri/src/auth.rs` + `src-tauri/src/middleware/` |
| **Shared Types** | `src/types/rbac.ts` (generated via `ts-rs`/`tauri-specta`) |
| **Permission Prefix** | `Permissions::*` (base space; modules extend with `*Clearance::*`) |

**Triggers — load this module when:**
- Implementing ANY new IPC command (every command wraps `enforce_rbac` first).
- Defining a new module's clearance bitmask or role mapping.

**Dependencies:** none — this is the foundation every other module depends on. Pairs with the IPC firewall (`.source_playbook/Middleware/plan.md`), which runs its gates *around* `enforce_rbac`.

## Role
This playbook defines the Role-Based Access Control (RBAC) authorization architecture for the system's core modules. As the core security engineering team, our role is to enforce zero-trust, cryptographically verified, and hardware-isolated bitwise permissions at the native core boundary. We serve as the absolute gatekeeper ensuring that no client (desktop, web, or mobile) executes commands without verified access clearance.

## Clear Goals
- **Establish Native Singularity:** Enforce a strict zero-trust barrier where the native Rust core acts as the single source of truth for session authentication and RBAC clearance checks.
- **Ensure Multi-Surface Parity:** Harmonize sessions and permissions across Tauri desktop, mobile, and web layers.
- **Prevent IDOR and Privilege Escalation:** Block Indirect Object Reference attacks by verifying dynamic clearances against resource ownership.
- **Compile-Time Drift Elimination:** Guarantee frontend-backend type safety by auto-generating TypeScript permissions enums directly from Rust source definitions.
- **Synchronize Access States:** Propagate real-time session updates and revocation commands across all connected platforms instantly.

## Constraints
- **Untrusted Frontend:** Frontend code and browser/webview storage must be treated as completely public and insecure. Authorization checks in TSX are solely cosmetic.
- **Isolated Session State:** All authentication tokens and session states must reside in thread-safe, native Rust memory containers (such as a global `Mutex` or `RwLock`), never in browser cookies, local storage, or webview memory.
- **Single Source of Truth for Types:** Rust bitflags definitions and TypeScript enums must be generated from the same source file using `tauri-specta` or `ts-rs`. Handwritten duplicate mappings are strictly forbidden.
- **Lock-Step Rebuilds:** Any change to permissions or roles in the Rust core must immediately trigger a type compilation step to regenerate the frontend bindings.
- **Deny-by-Default:** Every access control gate must deny permission by default; explicit clearance is required for every command execution.
- **Secrets Isolation:** No credentials or API keys may be committed to version control. Runtime secrets must be loaded via local environment variables (`$env:EMPLOYEE_TRACKER_*`) and processed exclusively inside the Rust core.

## Success Criteria
- **Zero-Drift Sync:** Changes to Rust `Permissions` bitflags must compile automatically to TSX types and prevent build success if mismatch occurs.
- **IPC Command Guarding:** Every IPC command execution must wrap `enforce_rbac` and terminate with an `Access Denied` error vector before executing underlying business logic.
- **UI Bypass Prevention:** A manual override of the client UI component display state must still result in terminal rejection at the Rust middleware boundary.
- **Atomic Session Operations:** The thread-safe session Mutex handles state changes atomically without blocking the system I/O loop.
- **Synchronized Revocation:** Revoking permissions on the Hub instantly invalidates local Tauri Desktop session memory and mobile client tokens via SSE channels.

## Task
- **Task 1: Bitwise Capability Matrix Definition** — Implement the global bitwise capability matrix using the Rust `bitflags` crate and manage session states thread-safely.
- **Task 2: IPC Protection Middleware Interceptor** — Build the native core middleware layer to intercept IPC payloads and validate permissions.
- **Task 3: Zero-Sync Type Bridge Generation** — Set up automatic TS model generation from Rust source structures to guarantee type parity.
- **Task 4: TSX Higher-Order Guard Components** — Code the React providers and route-guards that read structural permission matrices.

## Steps
### Task 1: Bitwise Capability Matrix Definition
- **Action:** Implement the baseline global system permission flags using the `bitflags` crate in a dedicated `auth.rs` module.
- **Action:** Define the hierarchical enterprise role configurations (`Guest`, `Operator`, `Admin`) and map each role to its allowed bitmask flags:
  - `Permissions::READ_DATA    = 0b00000001` (Baseline system visibility clearance)
  - `Permissions::WRITE_DATA   = 0b00000010` (Standard records modification authority)
  - `Permissions::DELETE_DATA  = 0b00000100` (Administrative destructive clearance)
  - `Permissions::MANAGE_USERS = 0b00001000` (Security profile modification clearance)
- **Action:** Initialize a global thread-safe state container using `std::sync::Mutex` to manage the currently authenticated profile session.

### Task 2: IPC Protection Middleware Interceptor
- **Action:** Create a validation wrapper function named `enforce_rbac` inside the native core layer.
- **Action:** Program the middleware to intercept structural payloads, evaluate the current active bitmask against requirements, and return an explicit `Access Denied` error text vector on failure.
- **Verification:** Ensure that any macro validation intercepts execute ahead of system I/O processing loops.

### Task 3: Zero-Sync Type Bridge Generation
- **Action:** Integrate `tauri-specta` or `ts-rs` into the toolchain to compile Rust data models directly into front-end TypeScript files.
- **Action:** Map the bitwise values to TypeScript enums to prevent structural drifting during build updates.
- **Verification:** Assert that any compile-time adjustments to the Rust flags trigger a fresh build of the front-end binding schema.

### Task 4: TSX Higher-Order Guard Components
- **Action:** Build a React/Solid.tsx application `AuthProvider` to manage frontend state caching.
- **Action:** Create a reusable UI structural wrapper component named `GuardedRoute` or `HRModuleGuard` that reads client bitmask matrices to conditionally show or hide layout elements.
- **Verification:** Test the UI to ensure that if a user manually forces a hidden element to display using inspector tools, invoking the action still triggers a terminal rejection inside the native core environment.

## Rules
- **Rule 1:** The Rust native core serves as the single source of truth for authorization. All commands executed over the Inter-Process Communication (IPC) bridge must validate permission flags against a stateful, hardware-protected memory space before executing business logic.
- **Rule 2:** Frontend visibility checks are UX sugar only — the Rust core re-validates every call.
- **Rule 3:** Session state lives in a thread-safe native container; never in webview storage.
- **Rule 4:** Rust bitflags and TS enums must be generated from one source — no hand-written duplicates.
- **Rule 5:** Dynamically derive clearance bitmasks relative to the target record's owner (e.g., self, peer, manager reporting lines) to block Indirect Object Reference (IDOR) attacks.
- **Rule 6:** Deny access by default. If a command does not explicitly declare a required permission, it must be blocked.

## Information
### Flow Architecture
```
TSX GuardedRoute (cosmetic) → IPC firewall gates → enforce_rbac (bitmask AND check, deny-by-default) → business logic → audit ledger
```

```
+------------------+         Encrypted JSON IPC       +------------------+
|   TSX Frontend   | ==============================>  |  Rust Core Guard |
|  (Untrusted UI)  |                                  |  (Enforces RBAC) |
+------------------+                                  +------------------+
```

### Base Architectural Bitmask Space
- `Permissions::READ_DATA    = 0b00000001` (Baseline system visibility clearance)
- `Permissions::WRITE_DATA   = 0b00000010` (Standard records modification authority)
- `Permissions::DELETE_DATA  = 0b00000100` (Administrative destructive clearance)
- `Permissions::MANAGE_USERS = 0b00001000` (Security profile modification clearance)

## Output
- **Rust Core Auth Module:** `src-tauri/src/auth.rs` containing the `bitflags!` definition for permissions and global thread-safe state container.
- **Security Interceptor:** `src-tauri/src/middleware/` containing the validation wrapper `enforce_rbac`.
- **TypeScript Bindings:** `src/types/rbac.ts` containing the generated TypeScript equivalents of the RBAC structures.
- **Frontend Guards:** `src/modules/rbac/` containing React components: `AuthProvider`, `GuardedRoute` / `HRModuleGuard` and hooks.

## Backend, Frontend Sync Live Desktop, Mobile and Web
### 1. Unified Sync Architecture & Authentication
- **Multi-Surface Session Parity:** A unified session and clearance scheme is synchronized across Tauri Desktop, Web, and Mobile.
- **Bearer Tokens & SSE Channels:** Authorization updates, role changes, and session revocations are broadcast from the centralized sync hub (axum server) via Server-Sent Events (SSE) channels or WebSocket connection pools to keep all active client interfaces synchronized.
- **Network Protocol:** Communication with the central hub utilizes HTTPS with bearer token headers.

### 2. Offline Mode Queueing & Local Storage
- **Encrypted Local Queue:** Tauri Desktop and mobile clients queue database mutations locally in an encrypted SQLite database (`rusqlite` / SQLCipher) when offline.
- **Cryptographic Offline Signing:** Each queued action is signed locally using a cryptographic key and contains a timestamp and the user's current clearance state.
- **Sequence Draining:** Upon reconnecting, the client drains the queue sequentially. The central sync hub validates each queued operation's cryptographic signature and timestamp against the user's permissions.

### 3. Conflict Resolution & Firewall Integration
- **Server-Side Firewall Gates:** The sync hub mirrors the G1-G7 firewall validation gates (from `.source_playbook/Middleware/plan.md`) to re-verify incoming payload integrity and clearance flags.
- **Conflict Strategy:** Mutative state changes are reconciled using a Last-Write-Wins (LWW) resolution policy paired with strict logical vector clocks.
- **Instant Revocation:** If a user's role is demoted or disabled, the hub sends an immediate invalidation payload. Connected clients clear their thread-safe state containers and abort playback of any pending offline mutations that do not satisfy the updated clearance criteria.