# Middleware — AEGIS Security Gates & IPC Firewall

Middleware forms the zero-trust boundary of the `employee-tracker` architecture. Every request originating from any client surface must pass through the layered validation checks before executing business actions.

---

## 1. Directory Structure
- **Desktop client-side gates:** `src-tauri/src/middleware/` & `src-tauri/src/firewall.rs`
  - `src-tauri/src/middleware/aegis.rs`: Dynamic check pipeline for Tauri IPC invocations.
  - `src-tauri/src/firewall.rs`: Strict limits for field sizes and characters.
  - `src-tauri/src/auth.rs`: Bitmask permission logic and dynamic checks.
- **Sync Hub server-side gates:** `server/src/gates.rs` & `server/src/security.rs`
  - `server/src/gates.rs`: Body size limiting and data parsing gates.
  - `server/src/security.rs`: Bearer token authentication and velocity control checks.

---

## 2. The 7-Layer AEGIS Gate Pipeline

```mermaid
flowchart TD
    Req[Incoming Request] --> G1[G1: Session Binding / Workstation ID]
    G1 --> G2[G2: Input Constraints / Body Limit]
    G2 --> G3[G3: Sanitation / XSS Protection]
    G3 --> G4[G4: Rate Limiter / Velocity Lock]
    G4 --> G5[G5: Bitmask Permissions / RBAC]
    G5 --> G6[G6: Batch Size Caps]
    G6 --> G7[G7: Hash-Chained Audit Ledger]
    G7 --> Exec[Execute Action]
```

- **G1 — Session Binding & Workstation Verification:**
  - Enforces session tokens. Desktop client ties session state strictly in Rust memory (not webview localStorage).
  - Sync server requires the `x-workstation-id` header matching the workstation key fingerprint.
- **G2 — Input Constraints & Length Limits:**
  - Blocks requests exceeding size thresholds (e.g. `MAX_BODY_BYTES = 256KB`).
  - Restricts field lengths (e.g., employee codes restricted to a maximum size).
- **G3 — Input Sanitation:**
  - Standardizes text inputs and strips formatting/dangerous script strings to defend against injection attacks.
- **G4 — Velocity Lock & Rate Limiting:**
  - Mitigates brute-force authentication. Tracks login attempts and enforces lockout duration penalties.
- **G5 — Bitwise RBAC Clearances:**
  - Authenticates users against bitmask masks (`clearance_mask`, `attendance_mask`, etc.) using bitwise flags (e.g., `EssAccess::READ_PROFILE = 0b0000_0001`).
  - Re-evaluates permissions dynamically based on the component slug and action string (e.g., `"hike-gates:APPROVE"`).
- **G6 — Batch Size Caps:**
  - Prevents denial-of-service queries by limiting maximum items in arrays/collections (e.g. `MAX_BATCH = 4096`).
- **G7 — Cryptographic Audit Ledger:**
  - Mutations generate SHA-256 hash entries chained sequentially (using the hash of the previous row) inside `audit_ledger`, providing tamper evidence.
