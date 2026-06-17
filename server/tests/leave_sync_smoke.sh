#!/usr/bin/env bash
# leave_sync_smoke.sh — bog-6 SC#1/#2/#4 integration smoke test.
#
# Drives the real running hub (public nginx door, default :8088) through the full
# cross-surface leave propagation and asserts:
#   1. an applicant's submission PERSISTS a `leave_applied` notification on the
#      approver's inbox with action_state="pending" + request_id  (SC#1)
#   2. a manager approval flips that notification's action_state → "approved" in
#      Postgres (the same flip that the `leave_action_resolved` SSE pushes live)  (SC#2)
#   3. the submit→approve round trip completes under 1.5s of server latency        (SC#4)
#
# Usage:  HUB=http://localhost:8088 bash server/tests/leave_sync_smoke.sh
# Requires: curl + node on PATH and the docker stack up (docker compose up -d).
set -euo pipefail

HUB="${HUB:-http://localhost:8088}"
# Per-user passwords via env (never commit real secrets). Falls back to a single
# LEAVE_TEST_PASSWORD, then "password" for fresh dev seeds.
PASS="${LEAVE_TEST_PASSWORD:-password}"
APPLICANT="${APPLICANT:-EMP-3000}"   # team lead (submits)
APPROVER="${APPROVER:-EMP-1000}"     # HR admin (approves)
APPLICANT_PASS="${APPLICANT_PASS:-$PASS}"
APPROVER_PASS="${APPROVER_PASS:-$PASS}"
fail() { echo "FAIL: $*" >&2; exit 1; }

jget() { node -e "let s='';process.stdin.on('data',d=>s+=d).on('end',()=>{try{process.stdout.write(eval(process.argv[1]))}catch(e){process.stdout.write('')}})" "$1"; }

login() {
  # $1 = employee_code, $2 = password
  curl -s -X POST "$HUB/api/v1/auth/login_local" -H 'Content-Type: application/json' \
    -H "x-workstation-id: smoke-$1" \
    -d "{\"employee_code\":\"$1\",\"password\":\"$2\",\"os\":\"smoke\",\"cpu\":\"x\",\"ram\":\"x\",\"ip_address\":\"127.0.0.1\",\"latitude\":null,\"longitude\":null}" \
    | jget "(()=>{const o=JSON.parse(s);return o.token||''})()"
}

echo "→ hub: $HUB   applicant: $APPLICANT   approver: $APPROVER"
T_APP=$(login "$APPLICANT" "$APPLICANT_PASS"); [ -n "$T_APP" ] || fail "applicant login returned no token (check APPLICANT_PASS)"
T_MGR=$(login "$APPROVER" "$APPROVER_PASS");  [ -n "$T_MGR" ] || fail "approver login returned no token (check APPROVER_PASS)"

# Unique non-overlapping future WEEKDAY per run (skip weekends + known
# holidays/blackouts so evaluate_leave_days() always yields >0 working days).
OFFSET=$(( (RANDOM % 280) + 30 ))
SD=$(node -e "
const HOL=new Set(['2026-01-01','2026-07-04','2026-11-26','2026-12-25','2026-06-30','2026-12-24','2026-12-26','2026-12-31']);
let d=new Date(Date.now()+${OFFSET}*864e5);
for(let i=0;i<14;i++){const s=d.toISOString().slice(0,10);const dow=d.getUTCDay();if(dow!==0&&dow!==6&&!HOL.has(s)){console.log(s);break;}d=new Date(d.getTime()+864e5);}
")
ED="$SD"

# SC#4 budget covers server request/response propagation, measured via curl's own
# time_total (submit + approve) — NOT this harness's node-spawn + deliberate sleeps.
SUB_BODY=$(mktemp); SUB_T=$(curl -s -o "$SUB_BODY" -w '%{time_total}' -X POST "$HUB/api/v1/leave/request" \
  -H "Authorization: Bearer $T_APP" -H "x-workstation-id: smoke-$APPLICANT" -H 'Content-Type: application/json' \
  -d "{\"leave_type\":\"CasualLeave\",\"start_date\":\"$SD\",\"end_date\":\"$ED\",\"reason\":\"bog-6 smoke\"}")
SUB=$(cat "$SUB_BODY"); rm -f "$SUB_BODY"
echo "  submit: $SUB"
echo "$SUB" | grep -qi "submitted successfully" || fail "submit rejected: $SUB"

# Allow the fire-and-forget notification spawn to land.
sleep 0.4

NOTES=$(curl -s "$HUB/api/v1/notifications" -H "Authorization: Bearer $T_MGR" -H "x-workstation-id: smoke-$APPROVER")
RID=$(echo "$NOTES" | jget "(()=>{const a=JSON.parse(s).filter(n=>n.kind==='leave_applied'&&n.payload_json&&n.payload_json.action_state==='pending');return a.length?String(a[0].payload_json.request_id):''})()")
[ -n "$RID" ] || fail "no persisted pending leave_applied notification on approver inbox (SC#1)"
echo "  ✓ SC#1: approver has persisted pending notification, request_id=$RID"

APR_OUT=$(curl -s -o /dev/null -w '%{http_code} %{time_total}' -X POST "$HUB/api/v1/leave/request/$RID/approve" \
  -H "Authorization: Bearer $T_MGR" -H "x-workstation-id: smoke-$APPROVER")
APR=${APR_OUT%% *}; APR_T=${APR_OUT##* }
[ "$APR" = "200" ] || fail "approve returned HTTP $APR"

sleep 0.2
STATE=$(curl -s "$HUB/api/v1/notifications" -H "Authorization: Bearer $T_MGR" -H "x-workstation-id: smoke-$APPROVER" \
  | jget "(()=>{const n=JSON.parse(s).find(x=>x.kind==='leave_applied'&&String(x.payload_json&&x.payload_json.request_id)==='$RID');return n&&n.payload_json?n.payload_json.action_state:''})()")
[ "$STATE" = "approved" ] || fail "notification action_state did not flip to approved (got '$STATE') (SC#2)"
echo "  ✓ SC#2: notification action_state flipped to 'approved'"

ELAPSED=$(node -e "console.log(Math.round((${SUB_T}+${APR_T})*1000))")
echo "  server round-trip submit+approve: ${ELAPSED}ms (submit ${SUB_T}s + approve ${APR_T}s)"
[ "$ELAPSED" -lt 1500 ] || fail "server round trip ${ELAPSED}ms exceeded 1500ms budget (SC#4)"
echo "  ✓ SC#4: server round trip under 1.5s"

echo "PASS: leave sync propagation verified (SC#1, SC#2, SC#4)"
