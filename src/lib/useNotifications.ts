/**
 * useNotifications — surface-aware notification hook.
 * Desktop: Tauri event listener ("payslip-released") + 60s poll fallback.
 * Web/Mobile: SSE stream from /api/v1/notifications/stream + 60s poll fallback.
 */
import { useCallback, useEffect, useRef, useState } from "react";
import { transport } from "./transport";
import { uid } from "./uid";
import type { NotificationDto } from "../types";

const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const API_BASE = (import.meta.env.VITE_API_BASE_URL as string | undefined) ?? "/api";

export function useNotifications() {
  const [notifications, setNotifications] = useState<NotificationDto[]>([]);
  const [unreadCount, setUnreadCount] = useState(0);
  const esRef = useRef<EventSource | null>(null);
  const pollRef = useRef<ReturnType<typeof setInterval> | null>(null);

  const refetch = useCallback(async () => {
    try {
      const [notes, count] = await Promise.all([
        transport.getNotifications(50),
        transport.getUnreadNotificationCount(),
      ]);
      setNotifications(notes);
      setUnreadCount(count);
    } catch {
      // Silently ignore — network may be offline
    }
  }, []);

  const markRead = useCallback(
    async (id: string) => {
      const newCount = await transport.markNotificationRead(id);
      setUnreadCount(newCount);
      setNotifications((prev) =>
        prev.map((n) => (n.id === id ? { ...n, read_at: new Date().toISOString() } : n))
      );
    },
    []
  );

  const markAllRead = useCallback(async () => {
    await transport.markAllNotificationsRead();
    setUnreadCount(0);
    setNotifications((prev) => prev.map((n) => ({ ...n, read_at: n.read_at ?? new Date().toISOString() })));
  }, []);

  // Append a new notification from SSE/Tauri event
  const pushNew = useCallback((note: NotificationDto) => {
    setNotifications((prev) => [note, ...prev.slice(0, 49)]);
    setUnreadCount((c) => c + 1);

    // Browser notification (web) if permission granted
    if (!isTauri && "Notification" in window && Notification.permission === "granted") {
      new Notification(note.title, { body: note.body, icon: "/favicon.ico" });
    }
  }, []);

  // Clear unread badge + mark all read locally (no network) — used when another
  // device broadcasts `notifications_read_all` (Bug leave_bug §4).
  const clearAllLocal = useCallback(() => {
    setUnreadCount(0);
    setNotifications((prev) =>
      prev.map((n) => ({ ...n, read_at: n.read_at ?? new Date().toISOString() }))
    );
  }, []);

  // Flip a pending leave_applied notification's action_state in place (bug-5 §3) so
  // the bell buttons become a static chip in real time — driven by the
  // `leave_action_resolved` event AND an optimistic update on the approving device.
  const applyActionResolved = useCallback((requestId: number | string, actionState: string) => {
    const rid = String(requestId);
    setNotifications((prev) =>
      prev.map((n) => {
        if (n.kind !== "leave_applied") return n;
        const p =
          typeof n.payload_json === "string"
            ? (() => { try { return JSON.parse(n.payload_json as string); } catch { return {}; } })()
            : (n.payload_json ?? {});
        if (p && String((p as Record<string, unknown>).request_id) === rid) {
          return { ...n, payload_json: { ...(p as Record<string, unknown>), action_state: actionState } };
        }
        return n;
      })
    );
  }, []);

  useEffect(() => {
    // Initial load
    refetch();

    if (isTauri) {
      // Desktop: listen for Tauri events emitted by the core / relayed from the hub.
      const unlisteners: Array<() => void> = [];
      import("@tauri-apps/api/event").then(({ listen }) => {
        listen<{ kind: string; title: string; body: string; created_at: string; id: string }>(
          "payslip-released",
          (ev) => {
            pushNew({
              id: ev.payload.id ?? uid(),
              kind: "payslip_released",
              title: ev.payload.title,
              body: ev.payload.body,
              created_at: ev.payload.created_at,
              read_at: null,
            });
          }
        ).then((fn) => unlisteners.push(fn));
        listen("notifications-read-all", () => clearAllLocal()).then((fn) => unlisteners.push(fn));

        // Bug bug-2 §2: leave notifications reach the desktop core as relayed Tauri
        // events (`leave-applied` / `leave-approved` / `leave-rejected`). The relay
        // forwards only the event payload, so the title/body are reconstructed here.
        listen<{ applicant_name?: string; applicant_code?: string; leave_type?: string; request_id?: number; action_state?: string }>(
          "leave-applied",
          (ev) => {
            const p = ev.payload ?? {};
            pushNew({
              id: uid(),
              kind: "leave_applied",
              title: "New leave request",
              body: `${p.leave_type ?? "Leave"} applied by ${p.applicant_name ?? "an employee"}${p.applicant_code ? ` (${p.applicant_code})` : ""}`,
              created_at: new Date().toISOString(),
              read_at: null,
              // Carry request_id + action_state so the buttons render immediately (bug-5 §4).
              payload_json: p as Record<string, unknown>,
            });
            // Reconcile with the hub so the entry carries the authoritative payload
            // (real id + action_state) and the Approve/Reject buttons always render.
            refetch();
          }
        ).then((fn) => unlisteners.push(fn));

        // A manager (re)solved a request elsewhere → flip our matching bell entry,
        // then reconcile so the button→chip state is authoritative across devices.
        listen<{ request_id?: number; action_state?: string }>(
          "leave-action-resolved",
          (ev) => {
            const p = ev.payload ?? {};
            if (p.request_id != null && p.action_state) applyActionResolved(p.request_id, p.action_state);
            refetch();
          }
        ).then((fn) => unlisteners.push(fn));
        const onStatus = (kind: "leave_approved" | "leave_rejected", label: string) =>
          (ev: { payload?: { status?: string } }) => {
            const status = ev.payload?.status ?? label;
            pushNew({
              id: uid(),
              kind,
              title: `Leave ${status}`,
              body: `Your leave request was ${status.toLowerCase()}.`,
              created_at: new Date().toISOString(),
              read_at: null,
            });
          };
        listen<{ status?: string }>("leave-approved", onStatus("leave_approved", "Approved"))
          .then((fn) => unlisteners.push(fn));
        listen<{ status?: string }>("leave-rejected", onStatus("leave_rejected", "Rejected"))
          .then((fn) => unlisteners.push(fn));
      });

      // 60s fallback poll
      pollRef.current = setInterval(refetch, 60_000);

      return () => {
        unlisteners.forEach((fn) => fn());
        if (pollRef.current) clearInterval(pollRef.current);
      };
    } else {
      // Web/Mobile: SSE stream — EventSource can't send headers, so token AND the
      // workstation fingerprint (G1 binding) go in the query.
      const token = sessionStorage.getItem("et.token");
      if (token) {
        const ws = encodeURIComponent(transport.workstationId());
        const url = `${API_BASE}/v1/notifications/stream?token=${encodeURIComponent(token)}&ws=${ws}`;
        const es = new EventSource(url);
        esRef.current = es;

        es.onmessage = (ev) => {
          try {
            const data = JSON.parse(ev.data as string) as {
              kind: string; title: string; body: string; created_at: string; id: string;
            };
            pushNew({
              id: data.id ?? uid(),
              kind: data.kind as NotificationDto["kind"],
              title: data.title,
              body: data.body,
              created_at: data.created_at,
              read_at: null,
            });
          } catch { /* ignore malformed events */ }
        };

        // Cross-device "mark all read" clear (Bug leave_bug §4).
        es.addEventListener("notifications_read_all", () => clearAllLocal());

        // Leave events are pushed as NAMED SSE events (kind = event name), so they
        // bypass `onmessage` — subscribe explicitly so the bell lights up instantly
        // (Bug bug-1 §3): approvers get `leave_applied`, the applicant gets
        // `leave_approved` / `leave_rejected`.
        const onLeaveNote = (ev: Event) => {
          try {
            const data = JSON.parse((ev as MessageEvent).data as string) as {
              id?: string; kind: string; title: string; body: string; created_at: string;
              payload?: Record<string, unknown>;
            };
            pushNew({
              id: data.id || uid(),
              kind: data.kind as NotificationDto["kind"],
              title: data.title,
              body: data.body,
              created_at: data.created_at,
              read_at: null,
              // Map the SSE event payload → payload_json so it's interactive without a
              // reload (bug-5 §4); the leave_applied buttons read request_id/action_state.
              payload_json: data.payload ?? null,
            });
          } catch { /* ignore malformed events */ }
        };
        es.addEventListener("leave_applied", onLeaveNote);
        es.addEventListener("leave_approved", onLeaveNote);
        es.addEventListener("leave_rejected", onLeaveNote);

        // A manager resolved a request → flip our matching bell entry to a chip, live.
        es.addEventListener("leave_action_resolved", (ev) => {
          try {
            const data = JSON.parse((ev as MessageEvent).data as string) as { payload?: { request_id?: number; action_state?: string } };
            const p = data.payload ?? {};
            if (p.request_id != null && p.action_state) applyActionResolved(p.request_id, p.action_state);
          } catch { /* ignore */ }
        });

        es.onerror = () => {
          es.close();
          esRef.current = null;
        };
      }

      // 60s fallback poll (covers SSE reconnect gaps)
      pollRef.current = setInterval(refetch, 60_000);

      return () => {
        esRef.current?.close();
        esRef.current = null;
        if (pollRef.current) clearInterval(pollRef.current);
      };
    }
  }, [refetch, pushNew, clearAllLocal, applyActionResolved]);

  return { notifications, unreadCount, markRead, markAllRead, refetch, applyActionResolved };
}
