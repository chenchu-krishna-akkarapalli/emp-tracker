# Playbook Archives — Manifest

> Read-only history of `.source_playbook/` snapshots. The live folder stays the working
> copy; archives are point-in-time records. Restore by extracting next to (never over)
> the live folder and diffing.

| Archive | Date (UTC+5:30) | Files | SHA-256 (first 16) | State captured |
|---|---|---|---|---|
| `source_playbook_2026-06-14_0923.zip` | 2026-06-14 09:23 | 89 | `29D6A8A17ED085A8` | Captures `Bug/leave_bug.md` (NEW, queued — not started): G5 "No active session" fix on leave submit, real-time leave state sync (submit/approve/reject) across devices, SMTP leave-request alerts to manager/HR, live notifications SSE + "Mark All Read" broadcast. Attendance bug arc (5 specs) already resolved as of the prior snapshot. |
| `source_playbook_2026-06-13_2247.zip` | 2026-06-13 22:47 | 88 | `9AA0F530E35AFFD0` | Attendance bug arc resolved (5 Bug specs). Captures `Bug/dynamic-flow-btn.md` (resolved: auto-checkout on cross-device punch-in + full HR Live Monitor transparency **table** — ID, name, shift/ideal, date, punch-in/out, ticking timer, device config, IP, GPS, ledger shield), plus `attendance-smart`, `button-dynamic`, `attendence-flow`, `live-monitering-bug` (all resolved). Backend-authoritative state, hash-chained punches + verify, device telemetry, monitor firehose. |
| `source_playbook_2026-06-13_1811.zip` | 2026-06-13 18:11 | 85 | `13E9077AFAED9660` | Real-time attendance shipped: authoritative 1 Hz clock, cross-surface punch sync, org-wide HR Live Monitor + manager firehose. Captures `Bug/attendance-smart.md` (device-fingerprint / hardware-signed-punch / Android-UI spec — queued, not started) and `Bug/live-monitering-bug.md` (resolved: org-wide monitor, firehose SSE, Android Argon2/loopback/cache). |
| `source_playbook_2026-06-11_2305.zip` | 2026-06-11 23:05 | 82 | `FC14A00008DCA097` | Pre-Zoho HRMS alignment update to routing tree, core modules, and middleware plan. |
| `source_playbook_2026-06-11_2155.zip` | 2026-06-11 21:55 | 82 (+2 empty dirs) | `46E4219BAC74DB3A` | Routing cards on all 24 playbooks · AEGIS firewall plan (47 dossiers mapped) · Aurora design suite (system + UX research + 3 HTML mockups) · Knowledge base (index, hot cache, second-brain) · 2 agent contracts · implementation state: `rbac`/`core-hr`/`attendance`/`online-sync` wip — foundation slice + multi-surface build verified |

> A 21:43 snapshot of the same content was deleted: it was built with PS 5.1
> `Compress-Archive`, which writes backslash entry paths (zip-spec violation) — most
> viewers rendered it as a flat/empty listing, making folders appear missing.

**Create snapshots with:** `powershell -File archives\New-PlaybookArchive.ps1`
(never `Compress-Archive` — see the header comment in the script). The script verifies
per-folder counts and separator compliance before reporting the SHA-256.

**Verify integrity:** `Get-FileHash archives\<file> -Algorithm SHA256`
**Restore (inspect, never overwrite):** `Expand-Archive archives\<file> -DestinationPath archives\_restored_<date>`

*Policy: snapshot before any structural reorganization of the playbook world, after each
module ships, or before bulk edits by agents. Register every snapshot here — an
unregistered archive does not exist (same rule as skills/agents).*
