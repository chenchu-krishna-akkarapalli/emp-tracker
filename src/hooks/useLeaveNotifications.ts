/**
 * useLeaveNotifications — global real-time leave TOAST stream (bog-6 Task 3, SC 2).
 *
 * Distinct from the bell (persistent inbox) and `useLeaveSync` (re-query trigger):
 * this surfaces transient, system-style toasts the instant a leave lifecycle event
 * arrives, with no page reload:
 *   • employee gets `leave_approved` / `leave_rejected`  → success / status toast
 *   • approver gets `leave_applied`                       → "new request" toast
 *   • approver gets `leave_action_resolved` (other device) → "resolved elsewhere"
 *
 *  Web/Android: subscribes to the hub SSE named events.
 *  Desktop: the Rust core relays them as Tauri `leave-approved` / `leave-rejected`
 *  / `leave-applied` / `leave-action-resolved` window events (CSP blocks a direct
 *  webview→hub fetch). Reuses the existing event channels — no new auth surface.
 */
import { useCallback, useEffect, useState } from "react";
import { transport } from "../lib/transport";
import { uid } from "../lib/uid";

const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const API_BASE = (import.meta.env.VITE_API_BASE_URL as string | undefined) ?? "/api";

export type LiveToast = {
  id: string;
  tone: "ok" | "err" | "info";
  title: string;
  body?: string;
};

const TTL_MS = 5000;

export function useLeaveNotifications() {
  const [toasts, setToasts] = useState<LiveToast[]>([]);

  const dismiss = useCallback((id: string) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

  const push = useCallback((t: Omit<LiveToast, "id">) => {
    const id = uid();
    setToasts((prev) => [...prev.slice(-3), { ...t, id }]); // cap the stack
    setTimeout(() => setToasts((prev) => prev.filter((x) => x.id !== id)), TTL_MS);
  }, []);

  useEffect(() => {
    const statusToast = (status: string) =>
      push({
        tone: status === "Approved" ? "ok" : "err",
        title: `Leave ${status}`,
        body: `Your leave request was ${status.toLowerCase()}.`,
      });

    if (isTauri) {
      const unlisteners: Array<() => void> = [];
      import("@tauri-apps/api/event").then(({ listen }) => {
        listen<{ leave_type?: string; applicant_name?: string }>("leave-applied", (e) => {
          const p = e.payload ?? {};
          push({
            tone: "info",
            title: "New leave request",
            body: `${p.leave_type ?? "Leave"} from ${p.applicant_name ?? "an employee"}`,
          });
        }).then((fn) => unlisteners.push(fn));
        listen<{ status?: string }>("leave-approved", (e) => statusToast(e.payload?.status ?? "Approved"))
          .then((fn) => unlisteners.push(fn));
        listen<{ status?: string }>("leave-rejected", (e) => statusToast(e.payload?.status ?? "Rejected"))
          .then((fn) => unlisteners.push(fn));
        listen<{ action_state?: string }>("leave-action-resolved", (e) => {
          const s = e.payload?.action_state;
          if (s) push({ tone: s === "approved" ? "ok" : "err", title: `Request ${s}`, body: "Resolved on another device." });
        }).then((fn) => unlisteners.push(fn));
      });
      return () => unlisteners.forEach((fn) => fn());
    }

    const token = sessionStorage.getItem("et.token");
    if (!token) return;
    const ws = encodeURIComponent(transport.workstationId());
    const es = new EventSource(
      `${API_BASE}/v1/notifications/stream?token=${encodeURIComponent(token)}&ws=${ws}`
    );
    const parse = (ev: Event): { title?: string; body?: string; payload?: Record<string, unknown> } | null => {
      try { return JSON.parse((ev as MessageEvent).data as string); } catch { return null; }
    };
    es.addEventListener("leave_applied", (ev) => {
      const d = parse(ev);
      push({ tone: "info", title: d?.title ?? "New leave request", body: d?.body });
    });
    es.addEventListener("leave_approved", () => statusToast("Approved"));
    es.addEventListener("leave_rejected", () => statusToast("Rejected"));
    es.addEventListener("leave_action_resolved", (ev) => {
      const s = (parse(ev)?.payload?.action_state as string | undefined);
      if (s) push({ tone: s === "approved" ? "ok" : "err", title: `Request ${s}`, body: "Resolved on another device." });
    });
    es.onerror = () => es.close();
    return () => es.close();
  }, [push]);

  return { toasts, dismiss };
}
