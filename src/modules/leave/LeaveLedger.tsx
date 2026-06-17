/**
 * LeaveLedger — tabbed ledger switch for leave requests (Bug bug-1 §5).
 *
 * A reusable, presentational component: it categorizes a list of leave requests
 * into "Pending", "Approved", and "Rejected" tabs with an animated (CSS-transition)
 * underline switch. When `canApprove` is set, the Pending tab renders live
 * "Approve" / "Reject" controls bound to the supplied callbacks (which the parent
 * wires to `transport.approveLeaveRequest` / `rejectLeaveRequest`).
 *
 * State transitions are NOT performed here — the component only renders what the
 * server returns and delegates actions upward, so every Pending→Approved move
 * originates from a signed ledger change validated by the hub (Rules §1).
 */
import { useState } from "react";
import { AuroraButton, GhostButton } from "../../components/ui";
import type { LeaveRequestDto } from "../../types";

const LEAVE_TYPE_LABELS: Record<string, string> = {
  CasualLeave: "Casual Leave",
  SickLeave: "Sick Leave",
  EarnedLeave: "Earned Leave",
  LossOfPay: "Loss of Pay (LOP)",
};

type LedgerTab = "Pending" | "Approved" | "Rejected";

const TABS: { id: LedgerTab; label: string; status: string; tone: string }[] = [
  { id: "Pending", label: "Pending", status: "PendingManager", tone: "amber" },
  { id: "Approved", label: "Approved", status: "Approved", tone: "mint" },
  { id: "Rejected", label: "Rejected", status: "Rejected", tone: "rose" },
];

const TONE_CLASS: Record<string, string> = {
  amber: "border-amber/30 bg-amber/10 text-amber",
  mint: "border-mint/30 bg-mint/10 text-mint",
  rose: "border-rose/30 bg-rose/10 text-rose",
};

export function LeaveLedger({
  requests,
  canApprove = false,
  busyId = null,
  onApprove,
  onReject,
}: {
  requests: LeaveRequestDto[];
  canApprove?: boolean;
  busyId?: string | null;
  onApprove?: (id: string) => void;
  onReject?: (id: string) => void;
}) {
  const [tab, setTab] = useState<LedgerTab>("Pending");

  const counts: Record<LedgerTab, number> = {
    Pending: requests.filter((r) => r.status === "PendingManager").length,
    Approved: requests.filter((r) => r.status === "Approved").length,
    Rejected: requests.filter((r) => r.status === "Rejected").length,
  };

  const active = TABS.find((t) => t.id === tab)!;
  const rows = requests.filter((r) => r.status === active.status);

  return (
    <div className="glass rounded-2xl p-5 space-y-4">
      {/* ── Tab switch ── */}
      <div className="flex items-center gap-1 border-b border-line">
        {TABS.map((t) => {
          const isActive = t.id === tab;
          return (
            <button
              key={t.id}
              onClick={() => setTab(t.id)}
              className={`relative px-4 py-2.5 text-[13px] font-medium transition-colors duration-200 ${
                isActive ? "text-ink" : "text-faint hover:text-dim"
              }`}
            >
              <span className="flex items-center gap-2">
                {t.label}
                <span
                  className={`font-mono text-[10px] px-1.5 py-0.5 rounded-full border transition-colors ${
                    isActive ? TONE_CLASS[t.tone] : "border-line bg-glass text-faint"
                  }`}
                >
                  {counts[t.id]}
                </span>
              </span>
              {/* Animated underline */}
              <span
                className={`absolute left-0 -bottom-px h-0.5 w-full origin-left rounded-full bg-cyan transition-transform duration-300 ${
                  isActive ? "scale-x-100" : "scale-x-0"
                }`}
              />
            </button>
          );
        })}
      </div>

      {/* ── Filtered list ── */}
      <div className="space-y-3 max-h-[420px] overflow-y-auto pr-1">
        {rows.length === 0 ? (
          <div className="text-[13px] text-faint py-8 text-center">
            No {active.label.toLowerCase()} requests.
          </div>
        ) : (
          rows.map((r) => {
            const rid = String(r.id);
            return (
            <div
              key={rid}
              className="border border-line rounded-xl p-3.5 bg-glass/20 hover:bg-glasshi/30 transition flex flex-col md:flex-row md:items-center justify-between gap-3"
            >
              <div className="space-y-1 min-w-0">
                <div className="flex items-center gap-2 flex-wrap">
                  <span className="font-semibold text-[13.5px] text-ink">{r.full_name}</span>
                  <span className="font-mono text-[10px] text-faint">({r.employee_code})</span>
                  <span className="font-mono text-[10px] tracking-wide bg-violet/10 text-violet px-2 py-0.5 rounded">
                    {LEAVE_TYPE_LABELS[r.leave_type] || r.leave_type}
                  </span>
                </div>
                <div className="text-[12.5px] text-dim">
                  <span className="font-mono">{r.start_date}</span> to{" "}
                  <span className="font-mono">{r.end_date}</span> ·{" "}
                  <span className="font-mono font-semibold text-ink">{r.days} day(s)</span>
                  {r.loss_of_pay_days > 0 && (
                    <span className="text-rose font-mono"> ({r.loss_of_pay_days} LOP)</span>
                  )}
                </div>
                {r.reason && (
                  <p className="text-[12px] text-faint italic leading-snug truncate" title={r.reason}>
                    &ldquo;{r.reason}&rdquo;
                  </p>
                )}
              </div>

              {/* Pending → live action controls (only for approvers) */}
              {canApprove && r.status === "PendingManager" ? (
                <div className="flex gap-2 self-end md:self-center shrink-0">
                  <GhostButton
                    onClick={() => onReject?.(rid)}
                    disabled={busyId === rid}
                    className="px-3.5 py-1.5 !text-rose border-rose/30 hover:bg-rose/10 text-[12px]"
                  >
                    Reject
                  </GhostButton>
                  <AuroraButton
                    onClick={() => onApprove?.(rid)}
                    disabled={busyId === rid}
                    className="px-3.5 py-1.5 !text-void font-semibold text-[12px]"
                  >
                    {busyId === rid ? "…" : "Approve"}
                  </AuroraButton>
                </div>
              ) : (
                <span
                  className={`font-mono text-[10px] tracking-wider px-2.5 py-1 rounded-full shrink-0 border self-end md:self-center ${
                    TONE_CLASS[active.tone]
                  }`}
                >
                  {active.label}
                </span>
              )}
            </div>
            );
          })
        )}
      </div>
    </div>
  );
}
