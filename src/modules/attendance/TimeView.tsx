/**
 * Module `attendance` — punch terminal + offline queue console
 * (PLAYBOOK_TIME_ATTENDANCE Task 4, adapted per surface):
 *   desktop → native monotonic-verified punches queued in SQLite, batch-synced to the hub
 *   web/mobile → punches post straight to the hub ledger (no offline queue)
 */
import { useEffect, useState } from "react";
import { AuroraButton, ToastBox, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { AttendanceStateDto } from "../../types";
import { useAuth } from "../rbac/AuthProvider";
import { useAttendanceSync } from "../../hooks/useAttendanceSync";
import { useAuthoritativeTimer } from "../../hooks/useAuthoritativeTimer";

function fmt(ts: string | null): string {
  if (!ts) return "—";
  const d = new Date(ts);
  return d.toLocaleString(undefined, { hour: "2-digit", minute: "2-digit", day: "2-digit", month: "short" });
}

/** Parse a server-provided ISO check-in timestamp into epoch-ms (a fixed anchor,
 *  not a wall-clock read — elapsed is still driven by the authoritative tick). */
function toUnixMs(ts: string | null): number | null {
  if (!ts) return null;
  const ms = new Date(ts).getTime();
  return Number.isNaN(ms) ? null : ms;
}

export function TimeView() {
  const { session } = useAuth();
  const [state, setState] = useState<AttendanceStateDto | null>(null);
  const [toast, setToast] = useState<Toast>(null);
  const [busy, setBusy] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const isDesktop = transport.surface === "desktop";
  const device = transport.deviceInfo();
  const { formatElapsed, serverNowMs } = useAuthoritativeTimer();

  const loadState = async () => {
    const s = await transport.attendanceState();
    setState(s);
    return s;
  };

  // Cross-surface sync: a punch on ANY device triggers a re-query of the authoritative
  // backend state (never a local guess — Bug button-dynamic "No Frontend Presumption").
  useAttendanceSync(session?.employee_id?.toString(), () => {
    void loadState();
  });

  const autoSync = async (queued: number) => {
    if (!isDesktop || queued === 0) return;
    setSyncing(true);
    try {
      await transport.syncQueue();
      await loadState();
    } catch {
      // silent — user sees queue count, hub errors don't block punching
    } finally {
      setSyncing(false);
    }
  };

  useEffect(() => {
    void loadState().then((s) => autoSync(s.queued));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const clockedIn = state?.last_event_type === "in";
  const nextEvent: "in" | "out" = clockedIn ? "out" : "in";
  const checkInMs = clockedIn ? toUnixMs(state?.last_occurred_at ?? null) : null;

  const doPunch = async () => {
    setBusy(true);
    setToast(null);
    try {
      const res = await transport.punch(nextEvent);
      setToast({
        kind: "ok",
        text: `Punched ${res.event_type.toUpperCase()} at ${fmt(res.occurred_at)}${
          res.verified_offline ? ` — queued locally (${res.queued} pending sync)` : " — landed on the hub"
        }`,
      });
      const s = await loadState();
      void autoSync(s.queued); // fire-and-forget — push desktop punch to hub immediately
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message }); // tamper/sequence verdicts verbatim
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="max-w-[760px] space-y-5">
      {/* punch terminal */}
      <div className="glass rounded-2xl p-6 flex flex-col items-center gap-4 text-center">
        <div
          className={`w-3 h-3 rounded-full pulse-dot ${clockedIn ? "bg-mint" : "bg-faint"}`}
          aria-hidden
        />
        <div>
          <div className="font-display text-[20px] font-semibold">
            {clockedIn ? "Clocked in" : "Clocked out"}
          </div>
          <div className="text-[12.5px] text-dim font-mono mt-1">
            last event: {state?.last_event_type?.toUpperCase() ?? "none"} · {fmt(state?.last_occurred_at ?? null)}
          </div>
          {/* Active cross-device punch badge — backend-authoritative (which device
              the active punch-in came from), updated live via SSE re-query. */}
          {clockedIn && (
            <div className="mt-1.5 inline-flex items-center gap-1.5 rounded-full px-3 py-1 bg-mint/10 text-mint text-[11px] font-mono">
              <span className="w-1.5 h-1.5 rounded-full bg-mint pulse-dot" aria-hidden />
              Active Punch-In: {state?.device_type ?? "Device"}
              {state?.device_os ? ` (${state.device_os}${state.device_specs ? `, ${state.device_specs}` : ""})` : ""}
              {" "}at {fmt(state?.last_occurred_at ?? null)}
            </div>
          )}
          {clockedIn && checkInMs !== null && (
            <div className="font-mono text-[28px] tabular-nums text-cyan mt-2 tracking-wide">
              {serverNowMs === null ? "··:··:··" : formatElapsed(checkInMs)}
              <span className="block text-[10px] text-faint tracking-widest mt-0.5">
                AUTHORITATIVE SHIFT TIMER
              </span>
            </div>
          )}
          {/* Ledger integrity shield (Bug button-dynamic §4). */}
          {state && (state.last_event_type !== null) && (
            <div className="mt-1.5 inline-flex items-center gap-1 text-[10.5px] font-mono">
              {state.chain_verified ? (
                <span className="text-mint">🛡 Ledger Verified</span>
              ) : (
                <span className="text-rose">⚠ Audit Chain Tampered</span>
              )}
            </div>
          )}
        </div>
        <AuroraButton
          onClick={doPunch}
          disabled={busy || !state}
          className="h-[52px] w-full max-w-[360px] !rounded-2xl text-[15px]"
        >
          {busy ? "Crossing the gates…" : `PUNCH ${nextEvent.toUpperCase()}`}
        </AuroraButton>
        <div className="text-[11px] text-faint">
          {isDesktop
            ? "monotonic-clock verified · signed · queued offline-first"
            : "web surface — posts straight to the hub ledger"}
        </div>
        {/* Verified device signature for this session (Bug attendance-smart §3). */}
        <div className="flex flex-wrap items-center justify-center gap-x-2 text-[10.5px] font-mono text-faint">
          <span className="px-1.5 py-0.5 rounded bg-white/5 text-dim">
            {device ? `${device.device_os} · ${device.device_specs}` : isDesktop ? "native core device" : "device"}
          </span>
          {device?.ip_address && <span>{device.ip_address}</span>}
          {device && device.latitude !== null && device.longitude !== null && (
            <span className="text-mint">📍 verified</span>
          )}
        </div>
      </div>

      {/* queue / sync console */}
      <div className="glass rounded-2xl p-5 flex items-center gap-5">
        <div className="flex-1 grid grid-cols-2 gap-4">
          <div>
            <div className="text-[11px] font-mono tracking-wider text-faint">QUEUED (LOCAL)</div>
            <div className="font-mono text-[24px] mt-0.5 text-amber">{state?.queued ?? "—"}</div>
          </div>
          <div>
            <div className="text-[11px] font-mono tracking-wider text-faint">SYNCED (HUB)</div>
            <div className="font-mono text-[24px] mt-0.5 text-mint">{state?.synced_total ?? "—"}</div>
          </div>
        </div>
        <div className="flex flex-col items-end gap-1 shrink-0">
          {syncing ? (
            <span className="text-[11px] font-mono text-amber">⇅ syncing…</span>
          ) : (state?.queued ?? 0) === 0 ? (
            <span className="text-[11px] font-mono text-mint">✓ all surfaces in sync</span>
          ) : (
            <span className="text-[11px] font-mono text-amber">⚠ {state!.queued} pending hub</span>
          )}
          <span className="text-[10px] font-mono text-faint">
            {isDesktop ? "desktop · web · mobile" : "web · mobile"}
          </span>
        </div>
      </div>

      <ToastBox toast={toast} />
    </div>
  );
}
