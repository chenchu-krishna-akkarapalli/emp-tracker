/**
 * Module `leave` — Leave Management & Accrual Console.
 * Visualizes personal balances, upcoming time-off, corporate holidays,
 * blackout dates, teammate absences, and manager approval interfaces.
 */
import { useEffect, useState, useMemo } from "react";
import { AuroraButton, GhostButton, ToastBox, KpiTile, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { LeaveBalanceDto, LeaveRequestDto } from "../../types";
import { LEAVE, ESS } from "../rbac/bits";
import { useAuth } from "../rbac/AuthProvider";
import { useLeaveSync } from "../../hooks/useLeaveSync";

// Regional holidays (PLAYBOOK_LEAVE_MANAGEMENT)
const HOLIDAYS: Record<string, string> = {
  "2026-01-01": "New Year's Day",
  "2026-07-04": "Independence Day",
  "2026-11-26": "Thanksgiving",
  "2026-12-25": "Christmas Day",
};

// Corporate blackout dates
const BLACKOUT_DATES: Record<string, string> = {
  "2026-06-30": "Financial Closing",
  "2026-12-24": "Year-End Blackout",
  "2026-12-25": "Year-End Blackout",
  "2026-12-26": "Year-End Blackout",
  "2026-12-31": "Year-End Blackout",
};

const LEAVE_TYPE_LABELS: Record<string, string> = {
  CasualLeave: "Casual Leave",
  SickLeave: "Sick Leave",
  EarnedLeave: "Earned Leave",
  LossOfPay: "Loss of Pay (LOP)",
};

const STATUS_BADGES: Record<string, { tone: "cyan" | "mint" | "amber" | "rose" | "violet" | "dim"; label: string }> = {
  Draft: { tone: "dim", label: "Draft" },
  PendingManager: { tone: "amber", label: "Pending" },
  Approved: { tone: "mint", label: "Approved" },
  Rejected: { tone: "rose", label: "Rejected" },
};

function parseDate(s: string): Date | null {
  const parts = s.split("-");
  if (parts.length !== 3) return null;
  const y = parseInt(parts[0], 10);
  const m = parseInt(parts[1], 10) - 1;
  const d = parseInt(parts[2], 10);
  if (isNaN(y) || isNaN(m) || isNaN(d)) return null;
  return new Date(y, m, d);
}

function formatDate(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

export function LeaveView() {
  const { session } = useAuth();
  const [balances, setBalances] = useState<LeaveBalanceDto[]>([]);
  const [requests, setRequests] = useState<LeaveRequestDto[]>([]);
  const [teamAbsences, setTeamAbsences] = useState<Record<string, number>>({});
  const [loading, setLoading] = useState(true);
  const [toast, setToast] = useState<Toast>(null);

  // Form State
  const [leaveType, setLeaveType] = useState("CasualLeave");
  const [startDate, setStartDate] = useState("");
  const [endDate, setEndDate] = useState("");
  const [reason, setReason] = useState("");
  const [submitting, setSubmitting] = useState(false);

  // Calendar State (centered around June 2026 by default as it is the current simulation time)
  const [currentMonth, setCurrentMonth] = useState(() => new Date(2026, 5, 1));

  // User Clearance bits helper
  const canLeave = (bits: number) => {
    return session ? (session.leave_clearance & bits) === bits : false;
  };
  const isManager = session ? ((session.clearance & ESS.MANAGER_REVIEW) !== 0 || (session.leave_clearance & LEAVE.EXECUTE_APPROVALS) !== 0) : false;

  const loadData = async () => {
    try {
      const [balList, reqList] = await Promise.all([
        transport.getLeaveBalances(),
        transport.getLeaveRequests(),
      ]);
      setBalances(balList);
      setRequests(reqList);

      // Fetch team absences for the current calendar month view
      const startStr = formatDate(new Date(currentMonth.getFullYear(), currentMonth.getMonth(), 1));
      const endStr = formatDate(new Date(currentMonth.getFullYear(), currentMonth.getMonth() + 1, 0));
      const absences = await transport.getTeamAbsences(startStr, endStr);
      const absMap: Record<string, number> = {};
      for (const a of absences) {
        absMap[a.date] = a.count;
      }
      setTeamAbsences(absMap);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    setLoading(true);
    loadData().catch((e: Error) => setToast({ kind: "err", text: e.message }));
  }, [currentMonth]);

  // Real-time: when this employee's leave is approved/rejected on any device, the
  // hub broadcasts `leave_sync` → re-query status badges + balances (Bug leave_bug §2).
  useLeaveSync({
    onLeaveSync: (p) => {
      if (!session || p.employee_id === String(session.employee_id)) {
        void loadData();
      }
    },
  });

  // Working days and blackout checks for the draft request
  const draftDetails = useMemo(() => {
    if (!startDate || !endDate) return { days: 0, blackouts: [] };
    const start = parseDate(startDate);
    const end = parseDate(endDate);
    if (!start || !end || start > end) return { days: 0, blackouts: [] };

    let workingDaysCount = 0;
    const blackouts: string[] = [];
    const curr = new Date(start);

    while (curr <= end) {
      const dateStr = formatDate(curr);
      if (BLACKOUT_DATES[dateStr]) {
        blackouts.push(dateStr);
      }
      const dayOfWeek = curr.getDay(); // 0 = Sun, 6 = Sat
      const isWeekend = dayOfWeek === 0 || dayOfWeek === 6;
      const isHoliday = !!HOLIDAYS[dateStr];

      if (!isWeekend && !isHoliday) {
        workingDaysCount += 1;
      }
      curr.setDate(curr.getDate() + 1);
    }
    return { days: workingDaysCount, blackouts };
  }, [startDate, endDate]);

  // Fetch teammate absences for specific selected range dynamically
  const [selectedRangeAbsences, setSelectedRangeAbsences] = useState<number>(0);
  useEffect(() => {
    if (!startDate || !endDate) {
      setSelectedRangeAbsences(0);
      return;
    }
    const start = parseDate(startDate);
    const end = parseDate(endDate);
    if (!start || !end || start > end) {
      setSelectedRangeAbsences(0);
      return;
    }

    transport
      .getTeamAbsences(startDate, endDate)
      .then((absList) => {
        const maxAbs = Math.max(0, ...absList.map((a) => a.count));
        setSelectedRangeAbsences(maxAbs);
      })
      .catch(() => setSelectedRangeAbsences(0));
  }, [startDate, endDate]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!startDate || !endDate || !reason) {
      setToast({ kind: "err", text: "Please complete all fields." });
      return;
    }

    const start = parseDate(startDate);
    const end = parseDate(endDate);
    if (!start || !end || start > end) {
      setToast({ kind: "err", text: "Start date must be on or before end date." });
      return;
    }

    // Blackout check validation
    const hasOverride = canLeave(LEAVE.ADMIN_OVERRIDE);
    if (draftDetails.blackouts.length > 0 && !hasOverride) {
      setToast({
        kind: "err",
        text: `Blocked: Dates overlap with a corporate blackout date (${draftDetails.blackouts.join(", ")}). Admin override is required.`,
      });
      return;
    }

    setSubmitting(true);
    setToast(null);

    try {
      const msg = await transport.submitLeaveRequest({
        leave_type: leaveType,
        start_date: startDate,
        end_date: endDate,
        reason: reason.trim(),
      });

      setToast({ kind: "ok", text: msg });
      setStartDate("");
      setEndDate("");
      setReason("");
      await loadData();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    } finally {
      setSubmitting(false);
    }
  };

  const handleApprove = async (id: string) => {
    setToast(null);
    try {
      await transport.approveLeaveRequest(id);
      setToast({ kind: "ok", text: "Leave request approved." });
      await loadData();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    }
  };

  const handleReject = async (id: string) => {
    setToast(null);
    try {
      await transport.rejectLeaveRequest(id);
      setToast({ kind: "ok", text: "Leave request rejected." });
      await loadData();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    }
  };

  // Calendar Math
  const calendarCells = useMemo(() => {
    const year = currentMonth.getFullYear();
    const month = currentMonth.getMonth();
    const firstDayIndex = new Date(year, month, 1).getDay(); // 0 = Sun, 1 = Mon, ...
    const daysInMonth = new Date(year, month + 1, 0).getDate();

    // Monday-based offset (0: Mon, 1: Tue, ..., 6: Sun)
    const startOffset = (firstDayIndex + 6) % 7;

    const cells: { dateStr: string; dayNum: number; isPadding: boolean }[] = [];

    // Padding cells from previous month
    for (let i = 0; i < startOffset; i++) {
      cells.push({ dateStr: "", dayNum: 0, isPadding: true });
    }

    // Actual month days
    for (let day = 1; day <= daysInMonth; day++) {
      const dateStr = `${year}-${String(month + 1).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
      cells.push({ dateStr, dayNum: day, isPadding: false });
    }

    return cells;
  }, [currentMonth]);

  const activeUserLeavesMap = useMemo(() => {
    const map: Record<string, boolean> = {};
    if (!session) return map;

    requests
      .filter((r) => r.employee_id === session.employee_id && r.status === "Approved")
      .forEach((r) => {
        const start = parseDate(r.start_date);
        const end = parseDate(r.end_date);
        if (!start || !end) return;
        const curr = new Date(start);
        while (curr <= end) {
          map[formatDate(curr)] = true;
          curr.setDate(curr.getDate() + 1);
        }
      });
    return map;
  }, [requests, session]);

  const changeMonth = (offset: number) => {
    setCurrentMonth((prev) => new Date(prev.getFullYear(), prev.getMonth() + offset, 1));
  };

  if (loading && balances.length === 0) {
    return (
      <div className="glass rounded-2xl p-6 text-dim text-sm animate-pulse">
        Accessing the balance ledger through the firewall…
      </div>
    );
  }

  const selectedBalance = balances.find((b) => b.leave_type === leaveType);
  const selectedAvailable = selectedBalance ? selectedBalance.balance - selectedBalance.pending_balance : 0;
  const balanceExceeded = draftDetails.days > selectedAvailable && leaveType !== "LossOfPay";

  const fieldClass =
    "w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-[14px] text-ink " +
    "placeholder:text-faint outline-none transition focus:border-cyan/60 " +
    "disabled:opacity-45 disabled:cursor-not-allowed";

  return (
    <div className="max-w-[1200px] space-y-6">
      {/* KPI Balances */}
      <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
        {balances.map((b) => {
          const tone =
            b.leave_type === "CasualLeave"
              ? "cyan"
              : b.leave_type === "SickLeave"
              ? "mint"
              : b.leave_type === "EarnedLeave"
              ? "violet"
              : "rose";

          const available = b.leave_type === "LossOfPay" ? b.balance : b.balance - b.pending_balance;
          const labelSuffix = b.leave_type === "LossOfPay" ? " (Total Unpaid Taken)" : " (Available)";

          return (
            <KpiTile
              key={b.leave_type}
              label={LEAVE_TYPE_LABELS[b.leave_type] + labelSuffix}
              value={available.toFixed(2)}
              tone={tone}
              aux={
                b.leave_type !== "LossOfPay" ? (
                  <div className="text-[10px] font-mono text-faint flex w-full justify-between">
                    <span>Ledger: {b.balance.toFixed(2)}</span>
                    <span className="text-amber">Pending: {b.pending_balance.toFixed(2)}</span>
                  </div>
                ) : (
                  <span className="text-[10px] font-mono text-faint">No limit carry-forward</span>
                )
              }
            />
          );
        })}
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        {/* Left Side: Request Form & Details */}
        <div className="lg:col-span-1 space-y-6">
          <div className="glass rounded-2xl p-5 space-y-4">
            <div className="font-display text-[16px] font-semibold">Request Time-Off</div>

            <form onSubmit={handleSubmit} className="space-y-4">
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">LEAVE TYPE</span>
                <select
                  className={fieldClass}
                  value={leaveType}
                  onChange={(e) => setLeaveType(e.target.value)}
                >
                  <option value="CasualLeave">Casual Leave</option>
                  <option value="SickLeave">Sick Leave</option>
                  <option value="EarnedLeave">Earned Leave</option>
                  <option value="LossOfPay">Loss of Pay (LOP)</option>
                </select>
              </label>

              <div className="grid grid-cols-2 gap-3">
                <label className="space-y-1.5">
                  <span className="text-[11px] font-mono tracking-wider text-faint">START DATE</span>
                  <input
                    type="date"
                    className={fieldClass}
                    value={startDate}
                    onChange={(e) => setStartDate(e.target.value)}
                    required
                  />
                </label>
                <label className="space-y-1.5">
                  <span className="text-[11px] font-mono tracking-wider text-faint">END DATE</span>
                  <input
                    type="date"
                    className={fieldClass}
                    value={endDate}
                    onChange={(e) => setEndDate(e.target.value)}
                    required
                  />
                </label>
              </div>

              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">REASON</span>
                <textarea
                  className={`${fieldClass} min-h-[64px] resize-none`}
                  placeholder="Justification for time-off..."
                  value={reason}
                  onChange={(e) => setReason(e.target.value)}
                  maxLength={200}
                  required
                />
              </label>

              {/* Dynamic calculations & alerts */}
              {startDate && endDate && (
                <div className="bg-glasshi rounded-xl p-3.5 space-y-2 text-[12.5px] border border-line">
                  <div className="flex justify-between">
                    <span className="text-dim">Net working days:</span>
                    <span className="font-mono text-ink font-semibold">{draftDetails.days} day(s)</span>
                  </div>

                  {draftDetails.blackouts.length > 0 && (
                    <div className="text-rose font-semibold flex gap-1 items-start mt-1">
                      <span>⚠️</span>
                      <span>
                        Overlaps corporate blackout ({draftDetails.blackouts.join(", ")}).{" "}
                        {canLeave(LEAVE.ADMIN_OVERRIDE) ? "Bypassed via Admin Override." : "Blocked."}
                      </span>
                    </div>
                  )}

                  {selectedRangeAbsences > 0 && (
                    <div className="text-amber flex gap-1 items-start mt-1">
                      <span>👥</span>
                      <span>
                        Presence Warning: Up to {selectedRangeAbsences} teammate(s) already approved off during this period.
                      </span>
                    </div>
                  )}

                  {balanceExceeded && (
                    <div className="text-cyan font-semibold flex gap-1 items-start mt-1">
                      <span>ℹ️</span>
                      <span>
                        Conversion notice: Requested ({draftDetails.days}) exceeds available ({selectedAvailable.toFixed(1)}).
                        The excess ({ (draftDetails.days - selectedAvailable).toFixed(1) } days) will auto-convert to LOP.
                      </span>
                    </div>
                  )}
                </div>
              )}

              <AuroraButton
                type="submit"
                disabled={submitting || (draftDetails.blackouts.length > 0 && !canLeave(LEAVE.ADMIN_OVERRIDE))}
                className="w-full h-10 text-[13.5px]"
              >
                {submitting ? "CROSSING THE FIREWALL..." : "SUBMIT TIME-OFF REQUEST"}
              </AuroraButton>
            </form>

            <ToastBox toast={toast} />
          </div>
        </div>

        {/* Right Side: Interactive Calendar Grid & Approvals */}
        <div className="lg:col-span-2 space-y-6">
          {/* Calendar */}
          <div className="glass rounded-2xl p-5 space-y-4">
            <div className="flex items-center justify-between">
              <div className="font-display text-[16px] font-semibold">
                Corporate Calendar ·{" "}
                <span className="text-cyan">
                  {currentMonth.toLocaleString("default", { month: "long", year: "numeric" })}
                </span>
              </div>
              <div className="flex gap-2">
                <GhostButton onClick={() => changeMonth(-1)} className="px-2.5 py-1 text-[12px]">
                  ◀
                </GhostButton>
                <GhostButton onClick={() => changeMonth(1)} className="px-2.5 py-1 text-[12px]">
                  ▶
                </GhostButton>
              </div>
            </div>

            {/* Grid */}
            <div className="grid grid-cols-7 gap-1 text-center font-mono text-[11px] text-faint mb-1">
              <div>MON</div>
              <div>TUE</div>
              <div>WED</div>
              <div>THU</div>
              <div>FRI</div>
              <div>SAT</div>
              <div>SUN</div>
            </div>

            <div className="grid grid-cols-7 gap-1.5">
              {calendarCells.map((cell, idx) => {
                if (cell.isPadding) {
                  return <div key={`pad-${idx}`} className="aspect-square bg-transparent" />;
                }

                const date = parseDate(cell.dateStr)!;
                const dayOfWeek = date.getDay();
                const isWeekend = dayOfWeek === 0 || dayOfWeek === 6;
                const holidayName = HOLIDAYS[cell.dateStr];
                const blackoutName = BLACKOUT_DATES[cell.dateStr];
                const hasMyLeave = activeUserLeavesMap[cell.dateStr];
                const absCount = teamAbsences[cell.dateStr] || 0;

                let cellClass =
                  "aspect-square rounded-xl border p-1.5 flex flex-col justify-between transition text-left cursor-default ";
                let borderClass = "border-line bg-glass/30 hover:bg-glasshi ";
                let textClass = "text-ink ";

                if (isWeekend) {
                  borderClass = "border-line bg-void text-faint ";
                }
                if (holidayName) {
                  borderClass = "border-cyan/35 bg-cyan/5 ";
                  textClass = "text-cyan ";
                }
                if (blackoutName) {
                  borderClass = "border-amber/35 bg-amber/5 ";
                  textClass = "text-amber ";
                }
                if (hasMyLeave) {
                  borderClass = "border-mint/50 bg-mint/15 ";
                  textClass = "text-mint font-semibold ";
                }

                return (
                  <div key={cell.dateStr} className={cellClass + borderClass + textClass}>
                    <div className="flex justify-between items-start">
                      <span className="font-mono text-[12px]">{cell.dayNum}</span>
                      {hasMyLeave && <span title="Approved Leave">🌴</span>}
                      {holidayName && (
                        <span className="text-[9px] font-sans px-1 bg-cyan/15 rounded" title={holidayName}>
                          H
                        </span>
                      )}
                      {blackoutName && (
                        <span className="text-[9px] font-mono text-amber" title={`Blackout: ${blackoutName}`}>
                          🔒
                        </span>
                      )}
                    </div>

                    {/* Team absences indicator */}
                    {absCount > 0 && (
                      <div
                        className="text-[9px] font-mono text-dim self-end mt-auto flex items-center gap-0.5"
                        title={`${absCount} colleague(s) absent`}
                      >
                        <span className="w-1.5 h-1.5 rounded-full bg-rose animate-pulse" />
                        <span>{absCount}</span>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>

            <div className="flex gap-4 flex-wrap text-[11.5px] text-dim font-mono pt-2 border-t border-line">
              <div className="flex items-center gap-1.5">
                <span className="w-2.5 h-2.5 rounded bg-mint/20 border border-mint/50" /> Approved Time-off
              </div>
              <div className="flex items-center gap-1.5">
                <span className="w-2.5 h-2.5 rounded bg-cyan/10 border border-cyan/35" /> Public Holiday
              </div>
              <div className="flex items-center gap-1.5">
                <span className="w-2.5 h-2.5 rounded bg-amber/10 border border-amber/35" /> Blackout Date
              </div>
              <div className="flex items-center gap-1.5">
                <span className="w-1.5 h-1.5 rounded-full bg-rose" /> Teammates Absent
              </div>
            </div>
          </div>

          {/* Approvals Panel (for Managers) */}
          {isManager && (
            <div className="glass rounded-2xl p-5 space-y-4">
              <div className="font-display text-[16px] font-semibold flex items-center gap-2">
                <span>Manager Approval Queue</span>
                <span className="font-mono text-[11px] bg-amber/15 text-amber px-2 py-0.5 rounded-full">
                  {requests.filter((r) => r.status === "PendingManager").length} Pending
                </span>
              </div>

              <div className="space-y-3 max-h-[300px] overflow-y-auto pr-1">
                {requests.filter((r) => r.status === "PendingManager").length === 0 ? (
                  <div className="text-[13px] text-faint py-3 text-center">
                    All queues clear. No pending approvals.
                  </div>
                ) : (
                  requests
                    .filter((r) => r.status === "PendingManager")
                    .map((r) => (
                      <div
                        key={r.id}
                        className="border border-line rounded-xl p-3.5 space-y-2 bg-glass/20 hover:bg-glasshi/30 transition flex flex-col md:flex-row md:items-center justify-between gap-4"
                      >
                        <div className="space-y-1">
                          <div className="flex items-center gap-2">
                            <span className="font-semibold text-[13.5px] text-ink">{r.full_name}</span>
                            <span className="font-mono text-[10px] text-faint">({r.employee_code})</span>
                            <span className="font-mono text-[10px] tracking-wide bg-violet/10 text-violet px-2 py-0.5 rounded">
                              {LEAVE_TYPE_LABELS[r.leave_type] || r.leave_type}
                            </span>
                          </div>
                          <div className="text-[12.5px] text-dim">
                            <span className="font-mono">{r.start_date}</span> to{" "}
                            <span className="font-mono">{r.end_date}</span> ·{" "}
                            <span className="font-mono font-semibold text-ink">{r.days} working day(s)</span>
                          </div>
                          {r.reason && (
                            <p className="text-[12px] text-faint italic leading-snug">
                              &ldquo;{r.reason}&rdquo;
                            </p>
                          )}
                        </div>

                        <div className="flex gap-2 self-end md:self-center">
                          <GhostButton
                            onClick={() => handleReject(String(r.id))}
                            className="px-3.5 py-1.5 !text-rose border-rose/30 hover:bg-rose/10 text-[12px]"
                          >
                            Reject
                          </GhostButton>
                          <AuroraButton
                            onClick={() => handleApprove(String(r.id))}
                            className="px-3.5 py-1.5 !text-void font-semibold text-[12px]"
                          >
                            Approve
                          </AuroraButton>
                        </div>
                      </div>
                    ))
                )}
              </div>
            </div>
          )}

          {/* Leave History List */}
          <div className="glass rounded-2xl p-5 space-y-4">
            <div className="font-display text-[16px] font-semibold">My Leave Requests</div>

            <div className="space-y-3 max-h-[350px] overflow-y-auto pr-1">
              {requests.filter((r) => r.employee_id === session?.employee_id).length === 0 ? (
                <div className="text-[13px] text-faint py-3 text-center">
                  No leave requests found.
                </div>
              ) : (
                requests
                  .filter((r) => r.employee_id === session?.employee_id)
                  .map((r) => {
                    const badge = STATUS_BADGES[r.status] || { tone: "dim", label: r.status };

                    return (
                      <div
                        key={r.id}
                        className="border border-line rounded-xl p-3.5 space-y-1.5 bg-glass/10 hover:bg-glass/20 transition flex items-center justify-between gap-4"
                      >
                        <div className="space-y-0.5 min-w-0">
                          <div className="flex items-center gap-2 flex-wrap">
                            <span className="font-mono text-[11.5px] bg-glasshi px-2 py-0.5 rounded text-ink">
                              {LEAVE_TYPE_LABELS[r.leave_type] || r.leave_type}
                            </span>
                            <span className="font-mono text-[12.5px] text-ink">
                              {r.start_date} to {r.end_date}
                            </span>
                          </div>
                          <div className="text-[12px] text-dim flex gap-2 items-center">
                            <span>{r.days} working day(s)</span>
                            {r.loss_of_pay_days > 0 && (
                              <span className="text-rose font-mono">
                                ({r.loss_of_pay_days} days LOP)
                              </span>
                            )}
                            <span className="text-faint">·</span>
                            <span className="text-faint font-mono">Sub: {r.created_at.split("T")[0]}</span>
                          </div>
                          {r.reason && (
                            <p className="text-[12px] text-faint truncate" title={r.reason}>
                              Reason: {r.reason}
                            </p>
                          )}
                        </div>

                        <span
                          className={`font-mono text-[10px] tracking-wider px-2.5 py-1 rounded-full shrink-0 border ${
                            badge.tone === "mint"
                              ? "border-mint/30 bg-mint/10 text-mint"
                              : badge.tone === "amber"
                              ? "border-amber/30 bg-amber/10 text-amber"
                              : badge.tone === "rose"
                              ? "border-rose/30 bg-rose/10 text-rose"
                              : "border-line bg-glass text-faint"
                          }`}
                        >
                          {badge.label}
                        </span>
                      </div>
                    );
                  })
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
