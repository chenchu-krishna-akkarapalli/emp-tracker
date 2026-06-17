/**
 * NotificationBell — top-bar notification button with unread badge + dropdown.
 * Reads from useNotifications; renders last 10 notifications with kind-specific
 * icons and relative timestamps.
 */
import { useEffect, useRef, useState } from "react";
import { useNotifications } from "../lib/useNotifications";
import type { NotificationDto } from "../types";
import { transport } from "../lib/transport";

const KIND_ICON: Record<NotificationDto["kind"], string> = {
  payslip_released: "📄",
  payroll_approved: "✅",
  tax_reminder: "⚠",
  system: "🔔",
  leave_applied: "🌴",
  leave_approved: "✅",
  leave_rejected: "🚫",
};

function relativeTime(iso: string): string {
  const diff = Date.now() - new Date(iso).getTime();
  const m = Math.floor(diff / 60_000);
  if (m < 1) return "just now";
  if (m < 60) return `${m}m ago`;
  const h = Math.floor(m / 60);
  if (h < 24) return `${h}h ago`;
  return `${Math.floor(h / 24)}d ago`;
}

/** Normalize payload_json across surfaces: hub returns an object, desktop a JSON
 *  string. Returns {} when absent or malformed. */
function parsePayload(p: NotificationDto["payload_json"]): Record<string, unknown> {
  if (!p) return {};
  if (typeof p === "string") {
    try { return JSON.parse(p) as Record<string, unknown>; } catch { return {}; }
  }
  return p;
}

export function NotificationBell() {
  const { notifications, unreadCount, markRead, markAllRead, applyActionResolved } = useNotifications();
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  // Close on outside click
  useEffect(() => {
    function handler(e: MouseEvent) {
      if (ref.current && !ref.current.contains(e.target as Node)) {
        setOpen(false);
      }
    }
    document.addEventListener("mousedown", handler);
    return () => document.removeEventListener("mousedown", handler);
  }, []);

  const visible = notifications.slice(0, 10);

  return (
    <div ref={ref} className="relative">
      {/* Bell button */}
      <button
        aria-label={`Notifications${unreadCount > 0 ? ` (${unreadCount} unread)` : ""}`}
        onClick={() => setOpen((o) => !o)}
        className="relative flex items-center justify-center w-9 h-9 rounded-lg hover:bg-white/5 transition-colors"
      >
        <span className="text-[18px] leading-none">🔔</span>
        {unreadCount > 0 && (
          <span className="absolute -top-0.5 -right-0.5 min-w-[16px] h-4 bg-rose-500 rounded-full text-[10px] font-bold text-white flex items-center justify-center px-1 animate-pulse">
            {unreadCount > 99 ? "99+" : unreadCount}
          </span>
        )}
      </button>

      {/* Dropdown */}
      {open && (
        <div
          className="absolute right-0 top-11 w-80 glass border border-line rounded-xl shadow-2xl z-50 overflow-hidden"
          style={{ background: "var(--color-surface)" }}
        >
          {/* Header */}
          <div className="flex items-center justify-between px-4 py-3 border-b border-line">
            <span className="text-[13px] font-semibold">Notifications</span>
            {unreadCount > 0 && (
              <button
                onClick={markAllRead}
                className="text-[11px] text-cyan hover:underline"
              >
                Mark all read
              </button>
            )}
          </div>

          {/* List */}
          <div className="max-h-80 overflow-y-auto divide-y divide-line">
            {visible.length === 0 ? (
              <div className="px-4 py-8 text-center text-[13px] text-dim">
                No notifications yet
              </div>
            ) : (
              visible.map((n) => (
                <NotificationRow
                  key={n.id}
                  note={n}
                  onRead={() => markRead(n.id)}
                  onResolve={applyActionResolved}
                />
              ))
            )}
          </div>

          {/* Footer */}
          <div className="px-4 py-2.5 border-t border-line flex justify-end">
            <button
              onClick={() => setOpen(false)}
              className="text-[11px] text-dim hover:text-cyan"
            >
              View all →
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

function NotificationRow({
  note,
  onRead,
  onResolve,
}: {
  note: NotificationDto;
  onRead: () => void;
  onResolve: (requestId: number | string, actionState: string) => void;
}) {
  const isUnread = !note.read_at;
  const [busy, setBusy] = useState<"approve" | "reject" | null>(null);

  const payload = parsePayload(note.payload_json);
  const requestId = payload.request_id as number | string | undefined;
  const actionState = (payload.action_state as string | undefined) ?? "pending";
  const isLeaveRequest = note.kind === "leave_applied" && requestId != null;

  async function resolve(kind: "approve" | "reject") {
    if (requestId == null) return;
    setBusy(kind);
    try {
      if (kind === "approve") await transport.approveLeaveRequest(String(requestId));
      else await transport.rejectLeaveRequest(String(requestId));
      // Optimistic flip on this device; other devices update via leave_action_resolved.
      onResolve(requestId, kind === "approve" ? "approved" : "rejected");
      if (isUnread) onRead();
    } catch {
      setBusy(null); // leave buttons so the manager can retry
    }
  }

  function handleDownload() {
    if (note.kind === "payslip_released") {
      const period = payload.period_id as string | undefined;
      if (period) window.open(transport.getPayslipDownloadUrl(period), "_blank");
    }
    if (isUnread) onRead();
  }

  return (
    <div
      onClick={() => isUnread && onRead()}
      className={`flex gap-3 px-4 py-3 cursor-pointer transition-colors hover:bg-white/4 ${
        isUnread ? "bg-white/2" : ""
      }`}
    >
      <span className="text-[18px] mt-0.5 flex-shrink-0">{KIND_ICON[note.kind]}</span>
      <div className="flex-1 min-w-0">
        <div className="flex items-start justify-between gap-2">
          <span className={`text-[13px] leading-snug ${isUnread ? "font-semibold text-ink" : "text-dim"}`}>
            {note.title}
          </span>
          {isUnread && (
            <span className="w-2 h-2 rounded-full bg-cyan flex-shrink-0 mt-1" aria-hidden />
          )}
        </div>
        <p className="text-[11.5px] text-dim mt-0.5 line-clamp-2">{note.body}</p>

        {/* Interactive leave approve/reject — pending shows buttons, resolved shows a chip (bug-5 §3) */}
        {isLeaveRequest && (
          <div className="mt-2" onClick={(e) => e.stopPropagation()}>
            {actionState === "pending" ? (
              <div className="flex gap-2">
                <button
                  disabled={busy !== null}
                  onClick={() => resolve("approve")}
                  className="px-2.5 py-1 rounded-md text-[11px] font-semibold bg-mint/15 text-mint border border-mint/30 hover:bg-mint/25 active:scale-95 transition disabled:opacity-50"
                >
                  {busy === "approve" ? "Approving…" : "Approve"}
                </button>
                <button
                  disabled={busy !== null}
                  onClick={() => resolve("reject")}
                  className="px-2.5 py-1 rounded-md text-[11px] font-semibold bg-rose/15 text-rose border border-rose/30 hover:bg-rose/25 active:scale-95 transition disabled:opacity-50"
                >
                  {busy === "reject" ? "Rejecting…" : "Reject"}
                </button>
              </div>
            ) : (
              <span
                className={`inline-block px-2 py-0.5 rounded-md text-[10.5px] font-semibold border ${
                  actionState === "approved"
                    ? "bg-mint/15 text-mint border-mint/30"
                    : "bg-rose/15 text-rose border-rose/30"
                }`}
              >
                {actionState === "approved" ? "✓ Approved" : "✕ Rejected"}
              </span>
            )}
          </div>
        )}

        <div className="flex items-center justify-between mt-1.5">
          <span className="text-[10.5px] text-faint">{relativeTime(note.created_at)}</span>
          {note.kind === "payslip_released" && (
            <button
              onClick={(e) => { e.stopPropagation(); handleDownload(); }}
              className="text-[10.5px] text-cyan hover:underline"
            >
              Download
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
