/**
 * useLeaveSync — real-time leave + notification sync (Bug leave_bug §2 & §4).
 *
 * Fires the supplied callbacks the instant the hub broadcasts:
 *   • `leave_sync`            — a leave request was approved/rejected → re-query.
 *   • `notifications_read_all` — another device cleared notifications → clear badge.
 *
 *  Web: subscribes to the hub SSE (named events).
 *  Desktop/mobile: the Rust core relays them as Tauri `leave-sync` /
 *  `notifications-read-all` events (the webview can't reach the hub directly — CSP).
 *
 * Bug bug-2 §1: a submission only broadcasts `leave_applied` (to approvers), never
 * `leave_sync`, so the approval dashboard never re-queried on Web/Mobile. We now also
 * treat `leave_applied` as a re-query trigger on every surface.
 */
import { useEffect, useRef } from "react";
import { transport } from "../lib/transport";

const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const API_BASE = (import.meta.env.VITE_API_BASE_URL as string | undefined) ?? "/api";

type Handlers = {
  onLeaveSync?: (payload: { employee_id: string; status: string }) => void;
  onReadAll?: (payload: { employee_id: string }) => void;
};

export function useLeaveSync(handlers: Handlers): void {
  const ref = useRef(handlers);
  ref.current = handlers;

  useEffect(() => {
    if (isTauri) {
      const unlisteners: Array<() => void> = [];
      import("@tauri-apps/api/event").then(({ listen }) => {
        listen<{ employee_id: string; status: string }>("leave-sync", (e) =>
          ref.current.onLeaveSync?.(e.payload)
        ).then((fn) => unlisteners.push(fn));
        // A new request was submitted (relayed to approvers) → re-query the queue.
        listen("leave-applied", () =>
          ref.current.onLeaveSync?.({ employee_id: "", status: "Applied" })
        ).then((fn) => unlisteners.push(fn));
        listen<{ employee_id: string }>("notifications-read-all", (e) =>
          ref.current.onReadAll?.(e.payload)
        ).then((fn) => unlisteners.push(fn));
      });
      return () => {
        unlisteners.forEach((fn) => fn());
      };
    }

    const token = sessionStorage.getItem("et.token");
    if (!token) return;
    const ws = encodeURIComponent(transport.workstationId());
    const es = new EventSource(
      `${API_BASE}/v1/notifications/stream?token=${encodeURIComponent(token)}&ws=${ws}`
    );
    const parse = (ev: Event) => {
      try {
        return JSON.parse((ev as MessageEvent).data as string) as { payload?: Record<string, string> };
      } catch {
        return null;
      }
    };
    es.addEventListener("leave_sync", (ev) => {
      const d = parse(ev);
      if (d?.payload) ref.current.onLeaveSync?.(d.payload as { employee_id: string; status: string });
    });
    // A new request was submitted (broadcast to approvers as `leave_applied`) →
    // re-query the queue so Web/Mobile dashboards update live (Bug bug-2 §1).
    es.addEventListener("leave_applied", () => {
      ref.current.onLeaveSync?.({ employee_id: "", status: "Applied" });
    });
    es.addEventListener("notifications_read_all", (ev) => {
      const d = parse(ev);
      if (d?.payload) ref.current.onReadAll?.(d.payload as { employee_id: string });
    });
    es.onerror = () => es.close();
    return () => es.close();
  }, []);
}
