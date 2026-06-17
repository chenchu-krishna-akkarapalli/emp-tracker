/**
 * Module `shifts` — Shift & Rota Scheduling Console.
 * Visualizes rota schedules, shift templates, night shift allowances,
 * rest-period compliance, and interactive assignment controls.
 */
import { useEffect, useState, useMemo } from "react";
import { AuroraButton, GhostButton, GlassCard, Chip, ToastBox, KpiTile, Switch, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { ShiftTemplateDto, RotaAssignmentDto } from "../../types";
import { SHIFT } from "../rbac/bits";
import { useAuth } from "../rbac/AuthProvider";

// Seeded/default employees to ensure grid is interactive even if no assignments exist yet.
const SEEDED_EMPLOYEES = [
  { id: "1", employee_code: "EMP-0001", full_name: "Demo Employee" },
  { id: "900", employee_code: "EMP-9000", full_name: "HR Administrator" },
];

function formatDate(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

function getMondayOfDate(d: Date): Date {
  const day = d.getDay();
  const diff = d.getDate() - day + (day === 0 ? -6 : 1); // adjust when day is sunday
  const mon = new Date(d);
  mon.setDate(diff);
  mon.setHours(0, 0, 0, 0);
  return mon;
}

// ── bitmask decode helper ────────────────────────────────────────────────────
function decodeSlotMask(mask: number): string {
  if (!mask || mask === 0) return "Off-Duty";
  
  const activeHours: number[] = [];
  for (let i = 0; i < 32; i++) {
    if ((mask & (1 << i)) !== 0) {
      activeHours.push(i);
    }
  }

  if (activeHours.length === 0) return "Off-Duty";

  // Check if it's a contiguous block
  let isContiguous = true;
  for (let i = 1; i < activeHours.length; i++) {
    if (activeHours[i] !== activeHours[i - 1] + 1) {
      isContiguous = false;
      break;
    }
  }

  const formatHour = (h: number) => {
    const nextDay = h >= 24;
    const hour24 = h % 24;
    const ampm = hour24 >= 12 ? "PM" : "AM";
    const hour12 = hour24 % 12 === 0 ? 12 : hour24 % 12;
    return `${hour12} ${ampm}${nextDay ? " (+1d)" : ""}`;
  };

  if (isContiguous) {
    const start = activeHours[0];
    const end = activeHours[activeHours.length - 1] + 1;
    return `${formatHour(start)} - ${formatHour(end)}`;
  } else {
    // Non-contiguous (e.g. split shift), summarize spans
    return activeHours.map(h => formatHour(h)).join(", ");
  }
}

export function RosterView() {
  const { session } = useAuth();
  const [templates, setTemplates] = useState<ShiftTemplateDto[]>([]);
  const [assignments, setAssignments] = useState<RotaAssignmentDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [toast, setToast] = useState<Toast>(null);

  // Roster navigation centered around June 12, 2026
  const [currentWeekMonday, setCurrentWeekMonday] = useState(() => getMondayOfDate(new Date(2026, 5, 12)));

  // Dialog State
  const [isTemplateDialogOpen, setIsTemplateDialogOpen] = useState(false);
  const [isAssignDialogOpen, setIsAssignDialogOpen] = useState(false);

  // Create Template Form State
  const [tmplName, setTmplName] = useState("");
  const [tmplColor, setTmplColor] = useState("cyan");
  const [tmplSlots, setTmplSlots] = useState<boolean[]>(() => Array(32).fill(false));
  const [tmplSubmitting, setTmplSubmitting] = useState(false);

  // Assignment Form State
  const [selectedEmp, setSelectedEmp] = useState<{ id: string; employee_code: string; full_name: string } | null>(null);
  const [selectedDate, setSelectedDate] = useState("");
  const [selectedShiftId, setSelectedShiftId] = useState<string>("off-duty");
  const [overrideConflict, setOverrideConflict] = useState(false);
  const [assignSubmitting, setAssignSubmitting] = useState(false);

  // Clearance helpers
  const canShift = (bits: number) => {
    return session ? (session.shift_clearance & bits) === bits : false;
  };

  const weekDates = useMemo(() => {
    const dates: Date[] = [];
    for (let i = 0; i < 7; i++) {
      const d = new Date(currentWeekMonday);
      d.setDate(currentWeekMonday.getDate() + i);
      dates.push(d);
    }
    return dates;
  }, [currentWeekMonday]);

  const weekRangeString = useMemo(() => {
    const start = weekDates[0];
    const end = weekDates[6];
    return `${start.toLocaleDateString("default", { month: "short", day: "numeric" })} - ${end.toLocaleDateString("default", { month: "short", day: "numeric", year: "numeric" })}`;
  }, [weekDates]);

  const loadData = async () => {
    try {
      const startStr = formatDate(weekDates[0]);
      const endStr = formatDate(weekDates[6]);

      const [tmplList, assignList] = await Promise.all([
        transport.getShiftTemplates(),
        transport.getRotaAssignments(startStr, endStr),
      ]);

      setTemplates(tmplList);
      setAssignments(assignList);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    setLoading(true);
    loadData().catch((e: Error) => setToast({ kind: "err", text: e.message }));
  }, [currentWeekMonday]);

  // Compute unique list of employees by combining seeds with assignments
  const employees = useMemo(() => {
    const map = new Map<string, { id: string; employee_code: string; full_name: string }>();
    SEEDED_EMPLOYEES.forEach(emp => map.set(emp.id, emp));
    
    assignments.forEach(assign => {
      const empId = String(assign.employee_id);
      if (!map.has(empId)) {
        map.set(empId, {
          id: empId,
          employee_code: assign.employee_code,
          full_name: assign.full_name,
        });
      }
    });

    return Array.from(map.values()).sort((a, b) => a.employee_code.localeCompare(b.employee_code));
  }, [assignments]);

  // Map of date_string + employee_id -> assignment
  const assignmentMap = useMemo(() => {
    const map = new Map<string, RotaAssignmentDto>();
    assignments.forEach(a => {
      map.set(`${a.employee_id}_${a.date_string}`, a);
    });
    return map;
  }, [assignments]);

  // KPIs
  const kpis = useMemo(() => {
    let totalHours = 0;
    let totalNightHours = 0;

    assignments.forEach(a => {
      totalHours += a.total_hours;
      totalNightHours += a.night_hours;
    });

    return {
      scheduledCount: assignments.filter(a => a.shift_id !== null).length,
      totalHours,
      totalNightHours,
    };
  }, [assignments]);

  // Handle Shift Template definition
  const handleDefineTemplate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!tmplName.trim()) {
      setToast({ kind: "err", text: "Please enter a template name." });
      return;
    }

    // Compute u32 mask from selected slots
    let slotMask = 0;
    tmplSlots.forEach((active, index) => {
      if (active) {
        slotMask |= (1 << index);
      }
    });

    if (slotMask === 0) {
      setToast({ kind: "err", text: "Please select at least one hour slot." });
      return;
    }

    setTmplSubmitting(true);
    setToast(null);

    try {
      const msg = await transport.defineShiftTemplate({
        name: tmplName.trim(),
        color: tmplColor,
        slot_mask: slotMask,
      });

      setToast({ kind: "ok", text: msg });
      setIsTemplateDialogOpen(false);
      setTmplName("");
      setTmplSlots(Array(32).fill(false));
      await loadData();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    } finally {
      setTmplSubmitting(false);
    }
  };

  // Handle Commit Assignment
  const handleCommitAssignment = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedEmp) return;

    setAssignSubmitting(true);
    setToast(null);

    try {
      const shiftId = selectedShiftId === "off-duty" ? null : BigInt(selectedShiftId);
      const msg = await transport.commitRotaAssignment({
        employee_id: BigInt(selectedEmp.id),
        shift_id: shiftId,
        date_string: selectedDate,
        override_conflict: overrideConflict,
      });

      setToast({ kind: "ok", text: msg });
      setIsAssignDialogOpen(false);
      setSelectedEmp(null);
      setOverrideConflict(false);
      await loadData();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    } finally {
      setAssignSubmitting(false);
    }
  };

  const navigateWeeks = (weeks: number) => {
    setCurrentWeekMonday(prev => {
      const next = new Date(prev);
      next.setDate(prev.getDate() + weeks * 7);
      return next;
    });
  };

  const toggleTmplSlot = (idx: number) => {
    setTmplSlots(prev => {
      const next = [...prev];
      next[idx] = !next[idx];
      return next;
    });
  };

  const getComputedTmplMask = () => {
    let mask = 0;
    tmplSlots.forEach((active, index) => {
      if (active) {
        mask |= (1 << index);
      }
    });
    return mask;
  };

  const getDayLabel = (d: Date) => {
    const label = d.toLocaleDateString("default", { weekday: "short" }).toUpperCase();
    const num = d.getDate();
    return (
      <div className="flex flex-col items-center">
        <span className="text-[10px] text-faint tracking-wider">{label}</span>
        <span className="text-[15px] font-semibold font-mono mt-0.5">{num}</span>
      </div>
    );
  };

  if (loading && templates.length === 0) {
    return (
      <div className="glass rounded-2xl p-6 text-dim text-sm animate-pulse">
        Accessing the shift database and compliance monitors through the firewall…
      </div>
    );
  }

  const fieldClass =
    "w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-[14px] text-ink " +
    "placeholder:text-faint outline-none transition focus:border-cyan/60 " +
    "disabled:opacity-45 disabled:cursor-not-allowed";

  return (
    <div className="max-w-[1200px] space-y-6">
      {/* Toast HUD */}
      <ToastBox toast={toast} />

      {/* KPI Dashboard */}
      <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
        <KpiTile
          label="Total Scheduled Shifts"
          value={String(kpis.scheduledCount)}
          tone="cyan"
          aux={
            <span className="text-[10px] font-mono text-faint">
              Active assignments this week
            </span>
          }
        />
        <KpiTile
          label="Night Shift Multipliers"
          value={`${kpis.totalNightHours.toFixed(0)}h`}
          tone="violet"
          aux={
            <span className="text-[10px] font-mono text-faint">
              Hours worked between 10PM - 6AM
            </span>
          }
        />
        <KpiTile
          label="Total Worked Hours"
          value={`${kpis.totalHours.toFixed(0)}h`}
          tone="mint"
          aux={
            <span className="text-[10px] font-mono text-faint">
              Gross capacity across team
            </span>
          }
        />
        <KpiTile
          label="Compliance Status"
          value="Enforced"
          tone="mint"
          aux={
            <span className="text-faint font-mono text-[10px]">
              11-hour rest limit active
            </span>
          }
        />
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-4 gap-6">
        {/* Templates Sidebar */}
        <div className="lg:col-span-1 space-y-6">
          <GlassCard className="p-5 space-y-4">
            <div className="flex items-center justify-between">
              <div className="font-display text-[15px] font-semibold">Shift Templates</div>
              {canShift(SHIFT.DEFINE_PATTERNS) && (
                <GhostButton
                  onClick={() => setIsTemplateDialogOpen(true)}
                  className="px-2.5 py-1 text-[11px]"
                >
                  + Define
                </GhostButton>
              )}
            </div>

            <div className="space-y-3">
              {templates.map(t => (
                <div
                  key={t.id}
                  className="border border-line rounded-xl p-3 bg-glass/10 hover:bg-glasshi/30 transition space-y-1.5"
                >
                  <div className="flex items-center justify-between">
                    <span className="font-semibold text-[13px]">{t.name}</span>
                    <Chip tone={t.color as any}>{t.color.toUpperCase()}</Chip>
                  </div>
                  <div className="text-[11px] font-mono text-faint">
                    {decodeSlotMask(t.slot_mask)}
                  </div>
                  <div className="text-[9px] font-mono text-dim flex justify-between">
                    <span>Mask: 0x{t.slot_mask.toString(16).toUpperCase()}</span>
                    <span>{(t.slot_mask.toString(2).match(/1/g) || []).length} hrs</span>
                  </div>
                </div>
              ))}
            </div>
          </GlassCard>
        </div>

        {/* virtualized schedule grid */}
        <div className="lg:col-span-3 space-y-6">
          <GlassCard className="p-5 space-y-4">
            <div className="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-4">
              <div>
                <div className="font-display text-[16px] font-semibold">Weekly Roster Calendar</div>
                <div className="text-[12px] text-faint mt-0.5">
                  11-hour rest period enforced. Overlaps blocked.
                </div>
              </div>

              <div className="flex items-center gap-2">
                <span className="font-mono text-[13px] text-cyan font-semibold mr-2">
                  {weekRangeString}
                </span>
                <GhostButton onClick={() => navigateWeeks(-1)} className="px-2.5 py-1.5 text-[12px]">
                  ◀ Prev Week
                </GhostButton>
                <GhostButton onClick={() => navigateWeeks(1)} className="px-2.5 py-1.5 text-[12px]">
                  Next Week ▶
                </GhostButton>
              </div>
            </div>

            {/* Grid Container */}
            <div className="border border-line rounded-xl overflow-hidden bg-glass/5">
              {/* Grid Header */}
              <div className="grid grid-cols-8 border-b border-line bg-glasshi/30 py-3 text-[11px] font-mono font-semibold text-faint">
                <div className="pl-4 col-span-1 flex items-center">EMPLOYEE</div>
                {weekDates.map((d, idx) => (
                  <div key={idx} className="col-span-1 text-center flex justify-center">
                    {getDayLabel(d)}
                  </div>
                ))}
              </div>

              {/* Grid Rows */}
              <div className="divide-y divide-line">
                {employees.map(emp => (
                  <div
                    key={emp.id}
                    className="grid grid-cols-8 py-2.5 items-center hover:bg-glasshi/10 transition"
                  >
                    {/* Employee cell */}
                    <div className="col-span-1 pl-4 min-w-0 pr-2">
                      <div className="font-semibold text-[13px] text-ink truncate" title={emp.full_name}>
                        {emp.full_name}
                      </div>
                      <div className="font-mono text-[10px] text-faint mt-0.5">{emp.employee_code}</div>
                    </div>

                    {/* Week days cells */}
                    {weekDates.map(date => {
                      const dateStr = formatDate(date);
                      const key = `${emp.id}_${dateStr}`;
                      const assign = assignmentMap.get(key);

                      let colorClass = "border-line bg-transparent text-faint hover:bg-glasshi/30 ";
                      let name = "Off-Duty";
                      let hoursText = "";

                      if (assign && assign.shift_id) {
                        const template = templates.find(t => t.id === assign.shift_id);
                        const color = template?.color || "dim";

                        if (color === "cyan") colorClass = "border-cyan/35 bg-cyan/10 text-cyan ";
                        else if (color === "mint") colorClass = "border-mint/35 bg-mint/10 text-mint ";
                        else if (color === "amber") colorClass = "border-amber/35 bg-amber/10 text-amber ";
                        else if (color === "rose") colorClass = "border-rose/35 bg-rose/10 text-rose ";
                        else if (color === "violet") colorClass = "border-violet/35 bg-violet/10 text-violet ";
                        else colorClass = "border-line bg-glass text-faint ";

                        name = template?.name || "Assigned";
                        hoursText = decodeSlotMask(assign.slot_mask);
                      }

                      const cellClickable = canShift(SHIFT.MODIFY_SCHEDULE);

                      return (
                        <div
                          key={dateStr}
                          className="col-span-1 px-1 flex justify-center"
                        >
                          <button
                            type="button"
                            disabled={!cellClickable}
                            onClick={() => {
                              setSelectedEmp(emp);
                              setSelectedDate(dateStr);
                              setSelectedShiftId(assign?.shift_id != null ? String(assign.shift_id) : "off-duty");
                              setOverrideConflict(false);
                              setIsAssignDialogOpen(true);
                            }}
                            className={`w-full py-2 px-1 rounded-xl border flex flex-col items-center justify-center text-center transition ${colorClass} ${
                              cellClickable ? "cursor-pointer active:scale-95" : "cursor-default"
                            }`}
                          >
                            <span className="text-[12px] font-semibold truncate max-w-full">{name}</span>
                            {hoursText && (
                              <span className="text-[9px] font-mono mt-0.5 opacity-80 scale-90 whitespace-nowrap truncate max-w-full">
                                {hoursText.split(" ")[0]} {hoursText.split(" ")[1]}
                              </span>
                            )}
                          </button>
                        </div>
                      );
                    })}
                  </div>
                ))}
              </div>
            </div>

            <div className="flex gap-4 flex-wrap text-[11.5px] text-dim font-mono pt-2 border-t border-line">
              <div className="flex items-center gap-1.5">
                <span className="w-2.5 h-2.5 rounded bg-cyan/10 border border-cyan/35" /> General Shift
              </div>
              <div className="flex items-center gap-1.5">
                <span className="w-2.5 h-2.5 rounded bg-violet/10 border border-violet/35" /> Night Shift
              </div>
              <div className="flex items-center gap-1.5">
                <span className="w-2.5 h-2.5 rounded bg-amber/10 border border-amber/35" /> Evening Shift
              </div>
              <div className="flex items-center gap-1.5">
                <span className="w-2.5 h-2.5 rounded border border-line" /> Off-Duty
              </div>
            </div>
          </GlassCard>
        </div>
      </div>

      {/* ── Dialog: Define Shift Template ────────────────────────────────────── */}
      {isTemplateDialogOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-void/60 backdrop-blur-sm p-4 animate-fade-in">
          <GlassCard className="w-full max-w-[550px] p-6 space-y-4 border border-line bg-void/80 shadow-2xl">
            <div className="flex items-center justify-between">
              <div className="font-display text-[17px] font-semibold">Define Shift Template</div>
              <button
                type="button"
                className="text-faint hover:text-ink transition font-mono text-[18px]"
                onClick={() => setIsTemplateDialogOpen(false)}
              >
                ×
              </button>
            </div>

            <form onSubmit={handleDefineTemplate} className="space-y-4">
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">TEMPLATE NAME</span>
                <input
                  type="text"
                  className={fieldClass}
                  placeholder="e.g. Morning Shift"
                  value={tmplName}
                  onChange={e => setTmplName(e.target.value)}
                  maxLength={50}
                  required
                />
              </label>

              <div className="grid grid-cols-2 gap-4">
                <label className="block space-y-1.5">
                  <span className="text-[11px] font-mono tracking-wider text-faint">THEME COLOR</span>
                  <select
                    className={fieldClass}
                    value={tmplColor}
                    onChange={e => setTmplColor(e.target.value)}
                  >
                    <option value="cyan">Cyan</option>
                    <option value="mint">Mint</option>
                    <option value="amber">Amber</option>
                    <option value="rose">Rose</option>
                    <option value="violet">Violet</option>
                  </select>
                </label>

                <div className="space-y-1.5">
                  <span className="text-[11px] font-mono tracking-wider text-faint">SLOT MASK PREVIEW</span>
                  <div className="bg-glasshi rounded-xl px-3.5 py-2 text-[13.5px] border border-line font-mono flex items-center justify-between text-ink">
                    <span>0x{getComputedTmplMask().toString(16).toUpperCase()}</span>
                    <span className="text-cyan">{decodeSlotMask(getComputedTmplMask())}</span>
                  </div>
                </div>
              </div>

              {/* 32-hour Slot Selector */}
              <div className="space-y-2">
                <div className="text-[11px] font-mono tracking-wider text-faint flex justify-between">
                  <span>WORKING HOURS (TOGGLE SLOTS)</span>
                  <span className="text-cyan">{(tmplSlots.filter(x => x).length)} hours selected</span>
                </div>

                {/* Day 1 Grid */}
                <div className="space-y-1">
                  <div className="text-[9px] font-mono text-faint">DAY 1 (24 hours)</div>
                  <div className="grid grid-cols-8 gap-1">
                    {Array.from({ length: 24 }).map((_, i) => {
                      const hour = i;
                      const label = hour % 12 === 0 ? 12 : hour % 12;
                      const suffix = hour >= 12 ? "p" : "a";
                      const active = tmplSlots[i];
                      return (
                        <button
                          key={i}
                          type="button"
                          onClick={() => toggleTmplSlot(i)}
                          className={`py-1.5 rounded-lg border text-[10px] font-mono font-semibold transition ${
                            active
                              ? "border-cyan/45 bg-cyan/15 text-cyan"
                              : "border-line bg-glass text-faint hover:bg-glasshi/30"
                          }`}
                        >
                          {label}{suffix}
                        </button>
                      );
                    })}
                  </div>
                </div>

                {/* Day 2 Grid */}
                <div className="space-y-1 pt-1.5">
                  <div className="text-[9px] font-mono text-faint">DAY 2 SPILLOVER (8 hours)</div>
                  <div className="grid grid-cols-8 gap-1">
                    {Array.from({ length: 8 }).map((_, i) => {
                      const idx = 24 + i;
                      const hour = i;
                      const label = hour === 0 ? 12 : hour;
                      const suffix = "a";
                      const active = tmplSlots[idx];
                      return (
                        <button
                          key={idx}
                          type="button"
                          onClick={() => toggleTmplSlot(idx)}
                          className={`py-1.5 rounded-lg border text-[10px] font-mono font-semibold transition ${
                            active
                              ? "border-violet/45 bg-violet/15 text-violet"
                              : "border-line bg-glass text-faint hover:bg-glasshi/30"
                          }`}
                        >
                          {label}{suffix}
                        </button>
                      );
                    })}
                  </div>
                </div>
              </div>

              <div className="flex justify-end gap-3 pt-3 border-t border-line">
                <GhostButton
                  onClick={() => setIsTemplateDialogOpen(false)}
                  className="px-4 py-2"
                >
                  Cancel
                </GhostButton>
                <AuroraButton
                  type="submit"
                  disabled={tmplSubmitting}
                  className="px-4 py-2 text-void"
                >
                  {tmplSubmitting ? "Defining..." : "Define Template"}
                </AuroraButton>
              </div>
            </form>
          </GlassCard>
        </div>
      )}

      {/* ── Dialog: Assign Shift ────────────────────────────────────────────── */}
      {isAssignDialogOpen && selectedEmp && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-void/60 backdrop-blur-sm p-4 animate-fade-in">
          <GlassCard className="w-full max-w-[420px] p-6 space-y-4 border border-line bg-void/80 shadow-2xl">
            <div className="flex items-center justify-between">
              <div className="font-display text-[16px] font-semibold">Assign Rota Shift</div>
              <button
                type="button"
                className="text-faint hover:text-ink transition font-mono text-[18px]"
                onClick={() => setIsAssignDialogOpen(false)}
              >
                ×
              </button>
            </div>

            <div className="bg-glasshi rounded-xl p-3 text-[12.5px] border border-line space-y-1">
              <div>
                Employee: <span className="font-semibold text-ink">{selectedEmp.full_name}</span>{" "}
                <span className="font-mono text-faint">({selectedEmp.employee_code})</span>
              </div>
              <div>
                Date: <span className="font-mono text-cyan font-semibold">{selectedDate}</span>
              </div>
            </div>

            <form onSubmit={handleCommitAssignment} className="space-y-4">
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">SHIFT PATTERN</span>
                <select
                  className={fieldClass}
                  value={selectedShiftId}
                  onChange={e => setSelectedShiftId(e.target.value)}
                >
                  <option value="off-duty">Off-Duty / Clear</option>
                  {templates.map(t => (
                    <option key={String(t.id)} value={String(t.id)}>
                      {t.name} ({decodeSlotMask(t.slot_mask)})
                    </option>
                  ))}
                </select>
              </label>

              {/* Override toggle */}
              <div className="bg-glasshi/20 rounded-xl p-3 border border-line space-y-2">
                <div className="flex items-center justify-between">
                  <div className="space-y-0.5">
                    <div className="text-[12px] font-semibold text-ink">Override Policy Conflicts</div>
                    <div className="text-[10px] text-faint max-w-[240px]">
                      Allows scheduling shifts with rest gaps &lt; 11 hours. Requires OVERRIDE_CONFLICT.
                    </div>
                  </div>
                  <Switch
                    label=""
                    checked={overrideConflict}
                    onToggle={setOverrideConflict}
                  />
                </div>
              </div>

              <div className="flex justify-end gap-3 pt-3 border-t border-line">
                <GhostButton
                  onClick={() => setIsAssignDialogOpen(false)}
                  className="px-4 py-2"
                >
                  Cancel
                </GhostButton>
                <AuroraButton
                  type="submit"
                  disabled={assignSubmitting}
                  className="px-4 py-2 text-void font-semibold"
                >
                  {assignSubmitting ? "Committing..." : "Commit Assignment"}
                </AuroraButton>
              </div>
            </form>
          </GlassCard>
        </div>
      )}
    </div>
  );
}
