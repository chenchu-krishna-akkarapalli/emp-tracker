/**
 * useMonitorSync — live org-wide punch firehose for the HR Live Monitor.
 *
 * Unlike useAttendanceSync (one employee's own events), this delivers EVERY
 * employee's punch so a manager's board updates the instant a teammate punches on
 * any surface — including mobile → desktop/web. Subscription is gated server-side
 * by ADJUST_TIMELOGS (the hook is only mounted behind that clearance).
 *
 *  • Web: EventSource → /api/v1/attendance/monitor/stream?token=&ws=
 *  • Desktop/mobile: the Rust core relays the firehose as a Tauri
 *    `attendance-monitor-sync` event (the webview can't reach the hub — CSP).
 */
import { useEffect, useRef } from "react";
import { transport } from "../lib/transport";
import type { AttendanceSyncEvent } from "./useAttendanceSync";

const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const API_BASE = (import.meta.env.VITE_API_BASE_URL as string | undefined) ?? "/api";

export function useMonitorSync(
  enabled: boolean,
  onSync: (event: AttendanceSyncEvent) => void
): void {
  const cbRef = useRef(onSync);
  cbRef.current = onSync;

  useEffect(() => {
    if (!enabled) return;

    const dispatch = (raw: Partial<AttendanceSyncEvent> | undefined) => {
      if (raw && raw.employee_id) cbRef.current(raw as AttendanceSyncEvent);
    };

    if (isTauri) {
      let unlisten: (() => void) | undefined;
      import("@tauri-apps/api/event").then(({ listen }) => {
        listen<AttendanceSyncEvent>("attendance-monitor-sync", (ev) =>
          dispatch(ev.payload)
        ).then((fn) => {
          unlisten = fn;
        });
      });
      return () => unlisten?.();
    }

    const token = sessionStorage.getItem("et.token");
    if (!token) return;
    const ws = encodeURIComponent(transport.workstationId());
    const es = new EventSource(
      `${API_BASE}/v1/attendance/monitor/stream?token=${encodeURIComponent(token)}&ws=${ws}`
    );
    es.addEventListener("attendance_sync", (ev) => {
      try {
        const data = JSON.parse((ev as MessageEvent).data as string) as {
          payload?: Partial<AttendanceSyncEvent>;
        };
        dispatch(data.payload);
      } catch {
        /* ignore malformed events */
      }
    });
    es.onerror = () => es.close();
    return () => es.close();
  }, [enabled]);
}
