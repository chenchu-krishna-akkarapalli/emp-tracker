/**
 * useAttendanceSync — delivers cross-surface punch events for one employee.
 *
 * A punch on ANY surface lands on the hub, which broadcasts an `attendance_sync`
 * event to every active session of that employee. This hook surfaces those events
 * so the punch button + live timer flip on the other surfaces with no reload.
 *
 *  • Web: subscribes to the hub SSE (`attendance_sync` named event).
 *  • Desktop/mobile: the Rust core relays the hub stream and emits a Tauri
 *    `attendance-sync` event (the webview can't reach the hub directly — CSP).
 */
import { useEffect, useRef } from "react";
import { transport } from "../lib/transport";

const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const API_BASE = (import.meta.env.VITE_API_BASE_URL as string | undefined) ?? "/api";

export type AttendanceSyncEvent = {
  employee_id: string;
  status: "in" | "out";
  occurred_at: string;
  server_unix_ms: number;
  // Smart-attendance device telemetry (present on hub broadcasts; optional).
  device_os?: string | null;
  device_specs?: string | null;
  device_type?: string | null;
  ip_address?: string | null;
  latitude?: number | null;
  longitude?: number | null;
};

export function useAttendanceSync(
  employeeId: string | undefined,
  onSync: (event: AttendanceSyncEvent) => void
): void {
  // Keep the latest callback without forcing a resubscribe each render.
  const cbRef = useRef(onSync);
  cbRef.current = onSync;

  useEffect(() => {
    if (!employeeId) return;

    const dispatch = (raw: Partial<AttendanceSyncEvent> | undefined) => {
      if (!raw || raw.employee_id !== employeeId) return;
      cbRef.current(raw as AttendanceSyncEvent);
    };

    if (isTauri) {
      // Desktop/mobile: the core emits the inner payload object directly.
      let unlisten: (() => void) | undefined;
      import("@tauri-apps/api/event").then(({ listen }) => {
        listen<AttendanceSyncEvent>("attendance-sync", (ev) => dispatch(ev.payload)).then(
          (fn) => {
            unlisten = fn;
          }
        );
      });
      return () => unlisten?.();
    }

    // Web: the SSE frame is the full NotificationEvent; the punch data is in `.payload`.
    const token = sessionStorage.getItem("et.token");
    if (!token) return;
    const ws = encodeURIComponent(transport.workstationId());
    const es = new EventSource(
      `${API_BASE}/v1/notifications/stream?token=${encodeURIComponent(token)}&ws=${ws}`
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
  }, [employeeId]);
}
