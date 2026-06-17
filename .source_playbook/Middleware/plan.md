# AEGIS — IPC Firewall Middleware Plan

> **Mission:** every Tauri IPC command in `employee-tracker` passes through a layered gate
> pipeline that behaves like a stateful application firewall. A command that fails any gate is
> **terminated, logged, and alerted — business logic never sees it.**
>
> Threat library: `.source_playbook/Middleware_Attack_types/` (47 dossiers — full coverage
> matrix in §4). Foundation: `core_modules/PLAYBOOK_RBAC_SECURITY.md`. Router: `/claude.md`.

---

## 1. Threat Model & Posture

- **Trust boundary:** the webview (`.tsx`) is fully attacker-controlled — assume dev-tools,
  memory editing, and script injection. The Rust core is the only trusted compute.
- **Default verdict:** deny. Unknown command, unknown field, unknown caller ⇒ `BLOCK`.
- **Fail closed:** any gate error (panic, timeout, malformed state) terminates the request.
- **Everything audited:** verdicts (allow and block) land in the append-only, hash-chained
  audit ledger. Tampering with the ledger is itself a detected event.

### 1.1 Zoho HRMS Security Parity & Hybrid Sync Posture
To compete with Zoho's enterprise-grade application firewalling (e.g., Zoho Shield and multi-tenant isolation layers), AEGIS implements:
1. **Multi-Surface Session Integrity:** Sessions map the active workstation and user profile across Mobile (webview/native client), Website (web app), and Desktop (Tauri runner) environments. Token fixation, device fingerprinting, and JWT replay attacks are invalidated at the G1 gate.
2. **Granular Field-Level Security:** In parity with Zoho's field permission engine, fields containing PII or sensitive parameters are dynamically masked, encrypted, or restricted based on the caller's active bitmask permissions (enforced at the G5 and G7 gates).
3. **Hybrid Sync Reconciler:** Outbound transactions from local SQLite databases are queued as cryptographic hashes, allowing the native Rust server hub (`server/`) to verify changes through centralized AEGIS middleware. Offline mutations are validated retroactively for temporal monotonicity to prevent "clock-manipulation" attendance theft.


## 2. Gate Pipeline Architecture

```
.tsx (untrusted) ──► [ G0 Surface ] build-time hardening: CSP, capabilities, isolation
                          │ runtime ▼
   ┌──────────────────────────────────────────────────────────────────────┐
   │  G1 IDENTITY   session validity · fixation/hijack checks · velocity   │
   │  G2 ENVELOPE   strict schema · size caps · nonce+HMAC · origin label  │
   │  G3 SANITIZE   canonicalize · null-strip · charset policy · patterns  │
   │  G4 INJECTION  SQL/XPath/Cmd/Eval/Path/SSRF/XSS family neutralizers   │
   │  G5 AUTHZ      enforce_rbac bitmask · object-ownership (anti-IDOR)    │
   │  G6 RESOURCE   rate buckets · payload/recursion caps · checked math   │
   │  ── business logic executes here (modules/<id>.rs) ──                 │
   │  G7 EGRESS     output encoding · PII redaction · export escaping ·    │
   │                audit append · alert thresholds                        │
   └──────────────────────────────────────────────────────────────────────┘
```

**Verdicts:** `ALLOW` · `BLOCK(reason)` · `BLOCK_AND_LOCK` (session revoked) ·
`BLOCK_AND_ALERT` (security event raised to `ai-monitoring` + admin queue).

## 3. Gate Specifications

### G0 — Surface Hardening (build-time, `tauri.conf.json` + CSP)
- CSP: `default-src 'self'; script-src 'self'; frame-ancestors 'none'; object-src 'none'` —
  no inline script, no remote content, no frames.
- Tauri capabilities: explicit per-window command allowlist; asset protocol scoped to app data
  dir; `shell` plugin disabled; updater signature pinned.
- Navigation lock: webview may never navigate off the bundled origin (kills redirect-class
  attacks before runtime).
- Windows loader hygiene: `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)` + signed
  sidecars only (binary planting).

### G1 — Identity & Session
- Sessions are Rust-side objects: random 256-bit ID, **re-issued on every privilege change**
  (kills fixation), bound to a workstation fingerprint (machine GUID + DPAPI-sealed key) —
  a token replayed from another host fails the binding check (kills hijack).
- Velocity engine (per-account AND global): exponential backoff after 3 failures, lockout at
  10/15 min, alert on distributed low-and-slow patterns (spraying) and on breach-list hits
  (stuffing). Argon2id for verifiers.
- Client-supplied identity hints (headers, payload fields like `x-forwarded-for`, `actor_id`)
  are **ignored** — actor identity comes only from the session object.

### G2 — Request Envelope Integrity
- Every command deserializes into a typed struct with `#[serde(deny_unknown_fields)]`;
  unknown/extra fields ⇒ `BLOCK`.
- Envelope carries `nonce` (monotonic per session) + HMAC over `(command, payload, nonce)`
  with the session key ⇒ replay and cross-context forgery (CSRF/XSRF analogues) die here.
- Webview origin label checked against the expected window label (IPC "CORS"): commands from
  unexpected webviews are blocked — preflight-equivalent scrutiny for a desktop shell.
- Hard caps: payload ≤ 256 KB (file ops use chunked vault API), string field ≤ 8 KB,
  array ≤ 4,096 items, JSON depth ≤ 16.

### G3 — Canonicalization & Sanitation
- NFC unicode normalization → **null-byte & C0 control strip** (`\0`, `%00`) → homoglyph
  flagging on identifier fields.
- Per-field charset policies (e.g. `employee_code: ^[A-Z0-9-]{4,12}$`); free-text fields get
  pattern screening for comment-injection tokens (`--`, `/*`, `*/`, `#` in query-adjacent
  fields) and script fragments (`<script`, `javascript:`, `on*=`).
- CRLF (`\r\n`) stripped from any value that can reach a header, log line, or webhook
  (response-splitting / log-forging neutralizer).

### G4 — Injection Neutralizers (family table in §4)
- **SQL/Blind SQL:** rusqlite **prepared statements only**; a CI lint (`deny_sql_format!`)
  fails the build on string-built SQL. Analytics uses the typed query grammar
  (`PLAYBOOK_HR_ANALYTICS.md`) — raw SQL never crosses the bridge.
- **Code/Eval/Function injection:** no `eval`-equivalents anywhere; workflow rules execute on
  a **data-driven interpreter** (enum AST, no dynamic code), per `HR_Workflow_Automation_Engine.md`.
- **Command injection:** no shell strings; if a process must spawn, arg-vector exec against a
  hardcoded binary allowlist, never user input in argv[0].
- **Path traversal:** vault paths resolve via `canonicalize()` then must be prefix-jailed to
  the app data root; `..`, symlinks out of jail, and UNC/device paths ⇒ `BLOCK_AND_ALERT`.
- **SSRF (webhooks):** outbound URLs validated against an admin allowlist; deny
  `127.0.0.0/8, 10/8, 172.16/12, 192.168/16, 169.254/16, ::1, fd00::/8`, deny redirects-follow,
  re-resolve DNS at send time (rebinding defense).
- **XSS / Reflected DOM:** React escaping + zero `dangerouslySetInnerHTML` (CI lint) + CSP
  no-inline as backstop; stored text re-encoded at egress (G7).
- **XPath/LDAP:** no dynamic XPath/LDAP queries exist in this architecture; gate keeps
  parameterized-only contract if a connector ever introduces them.
- **Buffer overflows:** safe Rust only; `unsafe` blocks require review tag `// SAFETY:`;
  FFI inputs length-checked; env vars read once at boot into typed config with length caps
  (env-var overflow vector closed).

### G5 — Authorization (RBAC + anti-IDOR)
- `enforce_rbac(required_bits)` runs for **every** command (deny-by-default registry — a
  command without a declared bitmask cannot compile into the router).
- **Object-level ownership:** every record fetch goes through `fetch_owned<T>(actor, id)`
  which joins ownership/scope (self, reporting line, department mask) — sequential-ID guessing
  (IDOR, forced browsing of records) returns the same `NotFound` as a missing row (no oracle).
- Locked UI ≠ security: G5 assumes the frontend lies (per RBAC playbook Task 4 verification).

### G6 — Resource & Financial Guards
- Token-bucket rate limits per command class: `auth: 5/min` · `mutation: 60/min` ·
  `query: 240/min` · `export: 6/hour`; bucket exhaustion ⇒ `BLOCK`, repeated ⇒ alert (local
  DoS / scripted-abuse defense).
- **Checked financial math everywhere** (`checked_add/mul`, `rust_decimal`): any overflow or
  precision drift ⇒ transaction abort + `BLOCK_AND_ALERT` — the "cash overflow" class
  (balance wrap-around, negative-amount tricks, rounding theft) dies at the type layer.
  Amount fields are validated `0 < x ≤ policy_cap` with currency-scale checks (2–4 dp).
- Recursion/cascade depth caps on workflow + checklist engines (automation loops can't be
  weaponized into resource exhaustion).

### G7 — Egress Governor & Audit
- Output encoding per sink: JSON (typed structs only) · filenames (slug-safe) ·
  **CSV/XLSX exports prefix-escape `= + - @ \t`** (formula/CSV injection) · webhook headers
  CRLF-stripped (splitting, second instance).
- PII redaction map applied by clearance: un-hashed exports require `EXPORT_RAW_DATA` and log
  `(actor, scope, row_count, hash)`.
- Append-only audit chain: `entry_hash = H(prev_hash ‖ entry)`; boot-time chain verification —
  a broken chain raises a tamper alert (ties into `attendance`/`ai-monitoring` tamper flags).
- Crypto policy (anti-cryptanalysis): ChaCha20-Poly1305 (AEAD) at rest, Argon2id for secrets,
  OS RNG only, versioned key headers + rotation, **no homebrew primitives** — CI denies
  `md5|sha1|ecb|xor_cipher` patterns.

### G-AI — MCP / Agent-Tool Hardening (cross-cutting)
For the AI layers (`ai-monitoring`, agent workflows):
- MCP server manifests are **pinned by hash**; a changed tool description fails closed
  (tool-poisoning defense — descriptions are attacker-reachable instruction surface).
- Tool descriptions/results are treated as **data, never instructions**; side-effectful tool
  calls require explicit human approval; scoped keys physically limit blast radius
  (see `Knowledge/claude-fable-second-brain.md` §4).

## 4. Coverage Matrix — all 47 dossiers

| # | Attack dossier (`Middleware_Attack_types/`) | Gate(s) | Primary defense |
|---|---|---|---|
| 1 | SQL_Injection.md | G4 | Prepared statements only + CI lint |
| 2 | Blind SQL Injection.md | G4, G7 | Same as #1 + uniform errors/timing (no oracle) |
| 3 | XPATH_Injection.md | G4 | No dynamic XPath; parameterized-only contract |
| 4 | Blind_XPath_Injection.md | G4, G7 | Same as #3 + uniform error responses |
| 5 | LDAP_Injection.md | G4 | No LDAP surface; encode-on-connector contract |
| 6 | Code_Injection.md | G0, G4 | No eval; CSP no-inline; AST-interpreted rules |
| 7 | Direct_Dynamic_Code_Evaluation_Eval_Injection.md | G4 | Data-driven workflow interpreter, zero dynamic code |
| 8 | Function_Injection.md | G2, G4 | Typed command registry — names never resolve dynamically |
| 9 | Command_Injection.md | G4 | No shell strings; arg-vector exec + binary allowlist |
| 10 | Comment_Injection_Attack.md | G3 | Comment-token screening on query-adjacent fields |
| 11 | Custom_Special_Character_Injection.md | G3 | Per-field charset allowlists + NFC canonicalization |
| 12 | Embedding_Null_Code.md | G3 | Null/C0 strip before any parse or path use |
| 13 | CSV_Injection.md | G7 | Formula-prefix escaping on every tabular export |
| 14 | xss.md | G0, G4, G7 | React escaping + CSP + egress re-encoding |
| 15 | Reflected_DOM_Injection.md | G4, G7 | No `dangerouslySetInnerHTML` (CI) + encoded responses |
| 16 | Content_Spoofing.md | G0, G7 | No remote content; typed UI strings; signed updates |
| 17 | Cross_Frame_Scripting.md | G0 | `frame-ancestors 'none'`; no iframes in shell |
| 18 | Clickjacking.md | G0 | Same as #17 — desktop webview never embeddable |
| 19 | Cross_Site_Tracing.md | G0 | No HTTP server/TRACE surface; CSP backstop |
| 20 | Cross_Site_History_Manipulation_(XSHM).md | G0 | Single-origin locked navigation; no cross-site state |
| 21 | csrf.md | G2 | Session-keyed HMAC + monotonic nonce per command |
| 22 | xsrf.md | G2 | Duplicate of #21 — same envelope defense |
| 23 | Session_fixation.md | G1 | Session ID re-issue on every auth/privilege change |
| 24 | Session_hijacking_attack.md | G1 | Workstation-bound tokens (DPAPI-sealed fingerprint) |
| 25 | Brute_force_attack.md | G1 | Exponential backoff + lockout + alert |
| 26 | Credential_stuffing.md | G1 | Breach-list screening + device binding + velocity |
| 27 | Password_Spraying_Attack.md | G1 | Global (cross-account) velocity correlation |
| 28 | ip_spoofing_via_http_headers.html.md | G1 | Client-supplied identity headers ignored entirely |
| 29 | insecure_direct_object_reference.md | G5 | `fetch_owned` ownership join + uniform NotFound |
| 30 | Forced_browsing.md | G0, G5 | No URL surface; per-command authz, deny-by-default |
| 31 | open_redirect.md | G0 | Navigation locked to bundled origin |
| 32 | Execution_After_Redirect_(EAR).md | G0, G5 | No redirect flow; authz re-checked per command |
| 33 | Form_action_hijacking.md | G0, G2 | No HTML form posts; typed IPC envelope only |
| 34 | HTTP_Response_Splitting.md | G3, G7 | CRLF strip at ingress + webhook-header egress filter |
| 35 | HTTP_Response_Splitting (1).md | G3, G7 | Duplicate dossier of #34 — same defense (flag for dedupe) |
| 36 | Cache_Poisoning.md | G0, G7 | No shared HTTP cache; derived stores rebuildable + verified |
| 37 | CORS_OriginHeaderScrutiny.md | G2 | Webview origin-label check per command |
| 38 | CORS_RequestPreflightScrutiny.md | G2 | Capability allowlist = preflight equivalent |
| 39 | Server_Side_Request_Forgery.md | G4 | Webhook URL allowlist + private-range deny + DNS re-resolve |
| 40 | Path_Traversal.md | G4 | Canonicalize + prefix jail to app data root |
| 41 | Binary planting.md | G0 | Safe DLL search order + signed sidecars + absolute paths |
| 42 | Buffer_overflow_attack.md | G4 | Safe Rust; reviewed `unsafe`; bounded FFI |
| 43 | Buffer_Overflow_via_Environment_Variables.md | G4 | Boot-time typed env parsing with length caps |
| 44 | Denial_of_Service.md | G2, G6 | Size caps + token buckets + depth limits |
| 45 | Cash_overflow.md | G6 | Checked decimal math; overflow ⇒ abort + alert |
| 46 | Cryptanalysis.md | G7 | AEAD + Argon2id + OS RNG + key rotation, no homebrew |
| 47 | MCP_Tool_Poisoning.md | G-AI | Hash-pinned manifests; tool text = data; human approval |

*Registry note:* #22 and #35 are duplicate dossiers — keep, but mark canonical (#21, #34) in
`Knowledge/MASTER_INDEX.md` housekeeping.

## 5. Rust Implementation Skeleton

```rust
// src-tauri/src/middleware/mod.rs
pub enum Verdict { Allow, Block(BlockReason), BlockAndLock(BlockReason), BlockAndAlert(SecurityEvent) }

pub trait Gate: Send + Sync {
    fn name(&self) -> &'static str;
    fn inspect(&self, ctx: &mut RequestCtx) -> Verdict;   // fail-closed: Err ⇒ Block
}

pub struct Firewall { gates: Vec<Box<dyn Gate>> }         // G1..G6 ordered, G7 wraps response

impl Firewall {
    pub fn run(&self, mut ctx: RequestCtx) -> Result<RequestCtx, Rejection> {
        for g in &self.gates {
            match g.inspect(&mut ctx) {
                Verdict::Allow => continue,
                v => { audit::record(&ctx, g.name(), &v); return Err(Rejection::from(v)); }
            }
        }
        Ok(ctx)
    }
}

// Every command registers through the macro — bitmask is compile-time mandatory:
firewall_command!(submit_timesheet_entry, requires = TimesheetClearance::LOG_HOURS, rate = MUTATION);
```

Files: `middleware/{mod,identity,envelope,sanitize,inject,authz,resource,egress}.rs` ·
config in `middleware/policy.toml` (caps, buckets, allowlists) — hot-reloaded, admin-signed.

## 6. Detection, Telemetry & Response

| Signal | Threshold | Response |
|---|---|---|
| Gate blocks per session | ≥ 5 / 10 min | `BLOCK_AND_LOCK` + admin alert |
| Injection-pattern hits (G3/G4) | 1 | Immediate `BLOCK_AND_ALERT` (no benign case) |
| Auth failures | 3 / account | Backoff; 10 ⇒ lockout + alert |
| Financial overflow / tamper | 1 | Transaction abort + `BLOCK_AND_ALERT` + ledger flag |
| Audit-chain break at boot | 1 | App enters read-only forensic mode |

Alerts route to the Action Queue (Design system) and the `ai-monitoring` anomaly feed.
All security telemetry obeys the cohort-of-5 anonymity floor for aggregate views.

## 7. Test Plan (red-team fixtures)

- `src-tauri/tests/firewall/` — one fixture file per dossier family: payload corpus
  (e.g. `' OR 1=1--`, `%00`, `=cmd|' /C calc'!A0`, `..\..\boot.ini`, CRLF strings,
  44-million-item arrays) asserting `Block*` verdicts and **uniform error bodies**.
- Property tests: financial ops never panic/wrap (proptest over i128/decimal edges).
- Replay test: captured valid envelope re-sent ⇒ nonce rejection.
- Chaos gate: random gate error injection ⇒ pipeline must fail closed.
- CI lints: string-built SQL, `dangerouslySetInnerHTML`, weak-crypto tokens, `unsafe` without
  `// SAFETY:` — build fails on any hit.

## 8. Rollout Phases

1. **P0 (with first module):** G0 config + G2 envelope + G5 `enforce_rbac` + audit append.
2. **P1:** G1 session engine, G3 sanitizers, prepared-statement lint.
3. **P2:** G4 neutralizer suite + red-team fixture corpus.
4. **P3:** G6 buckets + financial guards; G7 egress governor + hash-chained ledger.
5. **P4:** G-AI MCP pinning + anomaly feed into `ai-monitoring`.

*Definition of done per phase: every matrix row mapped to that phase's gates has a passing
red-team fixture, and the gate appears in the boot-time self-check report.*
