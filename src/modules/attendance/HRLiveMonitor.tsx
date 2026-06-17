/**
 * HR Live Attendance Monitor (PLAYBOOK_TIME_ATTENDANCE — manager surface).
 *
 * Organization-wide transparency board for ADJUST_TIMELOGS holders. Renders a full
 * audit table per employee: ID, name, shift + ideal time, date, punch-in/out times,
 * a live-ticking authoritative shift timer, device type + config, IP, GPS location,
 * and a ledger-integrity shield. Live updates arrive over the SSE/Tauri firehose;
 * the per-row timer ticks from the authoritative Rust clock (never the client clock).
 */
import { useEffect, useState } from "react";
import { transport } from "../../lib/transport";
import { useAuthoritativeTimer } from "../../hooks/useAuthoritativeTimer";
import { useMonitorSync } from "../../hooks/useMonitorSync";
import { HRModuleGuard } from "../rbac/AuthProvider";
import { ATTENDANCE } from "../rbac/bits";
import type { MonitorMemberDto } from "../../types";

// Live updates arrive over SSE/Tauri (useMonitorSync); this slow poll only catches
// roster membership changes (new hires / status no-ops) as a safety net.
const ROSTER_REFRESH_MS = 30_000;

const num = (v: bigint | number | null): number | null => (v === null ? null : Number(v));

function fmtClock(ms: number | null): string {
  if (ms === null) return "—";
  return new Date(ms).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
}
function fmtDate(ms: number | null): string {
  if (ms === null) return "—";
  return new Date(ms).toLocaleDateString(undefined, { day: "2-digit", month: "short", year: "numeric" });
}
function fmtIdeal(minutes: number | null): string {
  if (minutes === null) return "—";
  return `${Math.floor(minutes / 60)}h ${String(minutes % 60).padStart(2, "0")}m`;
}

export function HRLiveMonitor() {
  return (
    <HRModuleGuard
      bits={ATTENDANCE.ADJUST_TIMELOGS}
      space="attendance"
      requirementLabel="AttendanceClearance::ADJUST_TIMELOGS"
    >
      <MonitorBoard />
    </HRModuleGuard>
  );
}

function MonitorBoard() {
  const [members, setMembers] = useState<MonitorMemberDto[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    const load = async () => {
      try {
        const roster = await transport.getAttendanceMonitor();
        if (alive) {
          setMembers(roster);
          setError(null);
        }
      } catch (e) {
        if (alive) setError((e as Error).message);
      }
    };
    void load();
    const id = setInterval(load, ROSTER_REFRESH_MS);
    return () => {
      alive = false;
      clearInterval(id);
    };
  }, []);

  // Live firehose: patch the affected row the instant any teammate punches on any
  // surface. New faces / shift changes are picked up by the slow poll above.
  useMonitorSync(true, (e) => {
    setMembers((prev) => {
      if (!prev) return prev;
      let found = false;
      const next = prev.map((m) => {
        if (m.employee_id !== BigInt(e.employee_id)) return m;
        found = true;
        const ms = BigInt(e.server_unix_ms);
        return {
          ...m,
          status: e.status,
          check_in_unix_ms: e.status === "in" ? ms : null,
          last_punch_unix_ms: ms,
          punch_in_unix_ms: e.status === "in" ? ms : m.punch_in_unix_ms,
          punch_out_unix_ms: e.status === "out" ? ms : m.punch_out_unix_ms,
          device_type: e.device_type ?? m.device_type,
          device_os: e.device_os ?? m.device_os,
          device_specs: e.device_specs ?? m.device_specs,
          ip_address: e.ip_address ?? m.ip_address,
          last_lat: e.latitude ?? m.last_lat,
          last_lon: e.longitude ?? m.last_lon,
        };
      });
      return found ? next : prev;
    });
  });

  const clockedIn = (members ?? []).filter((m) => m.status === "in").length;

  const HEADERS = [
    "ID", "EMPLOYEE", "SHIFT / IDEAL", "DATE", "PUNCH IN", "PUNCH OUT",
    "ON SHIFT", "DEVICE / CONFIG", "IP", "LOCATION",
  ];

  return (
    <div className="space-y-5">
      <div className="flex items-end justify-between">
        <div>
          <h2 className="font-display text-[20px] font-semibold">Live Attendance Monitor</h2>
          <p className="text-[12px] text-dim mt-0.5">
            Organization-wide transparency board · device telemetry · authoritative shift timers · live
          </p>
        </div>
        <div className="text-right">
          <div className="font-mono text-[24px] text-mint leading-none">{clockedIn}</div>
          <div className="text-[10px] font-mono tracking-wider text-faint">CLOCKED IN NOW</div>
        </div>
      </div>

      {error && (
        <div className="glass rounded-xl px-4 py-3 text-[12.5px] text-rose font-mono">{error}</div>
      )}

      <div className="glass rounded-2xl overflow-hidden">
        <div className="overflow-x-auto">
          <table className="w-full min-w-[1080px] text-left border-collapse">
            <thead>
              <tr className="border-b border-line text-[10px] font-mono tracking-wider text-faint">
                {HEADERS.map((h) => (
                  <th key={h} className="px-3 py-2.5 font-normal whitespace-nowrap">{h}</th>
                ))}
              </tr>
            </thead>
            <tbody className="divide-y divide-line">
              {members === null ? (
                <tr><td colSpan={HEADERS.length} className="px-4 py-8 text-center text-[13px] text-dim">Loading roster…</td></tr>
              ) : members.length === 0 ? (
                <tr><td colSpan={HEADERS.length} className="px-4 py-8 text-center text-[13px] text-dim">No active employees.</td></tr>
              ) : (
                members.map((m) => <MonitorRow key={m.employee_id.toString()} member={m} />)
              )}
            </tbody>
          </table>
        </div>
      </div>
      <p className="text-[10.5px] text-faint font-mono">
        🛡 ledger-verified · ⚠ chain tampered · coordinates are PII, visible under your ADJUST_TIMELOGS clearance
      </p>
    </div>
  );
}

function MonitorRow({ member }: { member: MonitorMemberDto }) {
  const { formatElapsed, serverNowMs } = useAuthoritativeTimer();
  const isIn = member.status === "in";
  const checkInMs = num(member.check_in_unix_ms);
  const inMs = num(member.punch_in_unix_ms);
  const outMs = num(member.punch_out_unix_ms);
  const lat = num(member.last_lat);
  const lon = num(member.last_lon);
  const ideal = num(member.ideal_minutes);

  return (
    <tr className="text-[12px] align-top hover:bg-white/4">
      {/* ID */}
      <td className="px-3 py-3 font-mono text-cyan whitespace-nowrap">{member.employee_code}</td>
      {/* EMPLOYEE + shield */}
      <td className="px-3 py-3">
        <div className="flex items-center gap-2">
          <span className={`w-2 h-2 rounded-full shrink-0 ${isIn ? "bg-mint pulse-dot" : "bg-faint"}`} aria-hidden />
          <span className="truncate max-w-[160px]">{member.full_name}</span>
        </div>
        <div className="mt-1 text-[10px] font-mono">
          {member.chain_verified
            ? <span className="text-mint" title="Hash-chain intact">🛡 Verified</span>
            : <span className="text-rose" title="Ledger hash mismatch">⚠ Tampered</span>}
        </div>
      </td>
      {/* SHIFT / IDEAL */}
      <td className="px-3 py-3 whitespace-nowrap">
        <div>{member.shift_name ?? <span className="text-faint">Unassigned</span>}</div>
        <div className="text-[10.5px] font-mono text-faint">ideal {fmtIdeal(ideal)}</div>
      </td>
      {/* DATE */}
      <td className="px-3 py-3 font-mono text-dim whitespace-nowrap">{fmtDate(inMs ?? num(member.last_punch_unix_ms))}</td>
      {/* PUNCH IN */}
      <td className="px-3 py-3 font-mono text-mint whitespace-nowrap">{fmtClock(inMs)}</td>
      {/* PUNCH OUT */}
      <td className="px-3 py-3 font-mono text-amber whitespace-nowrap">{fmtClock(outMs)}</td>
      {/* ON SHIFT — authoritative ticking timer */}
      <td className="px-3 py-3 font-mono tabular-nums text-cyan whitespace-nowrap">
        {isIn && checkInMs !== null ? (serverNowMs === null ? "··:··:··" : formatElapsed(checkInMs)) : "—"}
      </td>
      {/* DEVICE / CONFIG */}
      <td className="px-3 py-3">
        <div className="flex flex-wrap items-center gap-1.5">
          {member.device_type && <span className="px-1.5 py-0.5 rounded bg-cyan/10 text-cyan text-[10.5px] font-mono">{member.device_type}</span>}
          {member.device_os && (
            <span className="text-[10.5px] font-mono text-faint">
              {member.device_os}{member.device_specs ? ` · ${member.device_specs}` : ""}
            </span>
          )}
          {!member.device_type && !member.device_os && <span className="text-faint">—</span>}
        </div>
      </td>
      {/* IP */}
      <td className="px-3 py-3 font-mono text-dim whitespace-nowrap">{member.ip_address ?? "—"}</td>
      {/* LOCATION */}
      <td className="px-3 py-3 whitespace-nowrap">
        {lat !== null && lon !== null ? (
          <a
            href={`https://www.openstreetmap.org/?mlat=${lat}&mlon=${lon}#map=16/${lat}/${lon}`}
            target="_blank" rel="noreferrer"
            className="text-cyan hover:underline font-mono text-[11px]"
          >
            📍 {lat.toFixed(4)}, {lon.toFixed(4)}
          </a>
        ) : <span className="text-faint">—</span>}
      </td>
    </tr>
  );
}
