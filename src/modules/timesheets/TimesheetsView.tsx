/**
 * Module `timesheets` — Timesheets & Billable Hours Console.
 * Weekly virtualized matrix grid for logging hours against projects/tasks,
 * with a 24h/day cap enforced in both the UI and the Rust core, locked-week
 * immutability guard, allocation checks, and an invoice-ready billing report.
 */
import { useEffect, useState, useMemo } from "react";
import {
  AuroraButton,
  GhostButton,
  GlassCard,
  Chip,
  ToastBox,
  KpiTile,
  type Toast,
} from "../../components/ui";
import { transport } from "../../lib/transport";
import type { ProjectDto, TimesheetEntryDto, ProjectAggregateDto, SubmitTimesheetEntry } from "../../types";
import { TIMESHEET } from "../rbac/bits";
import { useAuth } from "../rbac/AuthProvider";

// ── helpers ─────────────────────────────────────────────────────────────────

function formatDate(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

function getMondayOfDate(d: Date): Date {
  const day = d.getDay();
  const diff = d.getDate() - day + (day === 0 ? -6 : 1);
  const mon = new Date(d);
  mon.setDate(diff);
  mon.setHours(0, 0, 0, 0);
  return mon;
}

function getWeekDates(monday: Date): Date[] {
  return Array.from({ length: 7 }, (_, i) => {
    const d = new Date(monday);
    d.setDate(monday.getDate() + i);
    return d;
  });
}

function isCurrentWeekOrFuture(monday: Date): boolean {
  const now = getMondayOfDate(new Date());
  return monday >= now;
}

const DAY_LABELS = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];

// ── main component ───────────────────────────────────────────────────────────

export function TimesheetsView() {
  const { session } = useAuth();

  const [projects, setProjects] = useState<ProjectDto[]>([]);
  const [entries, setEntries] = useState<TimesheetEntryDto[]>([]);
  const [report, setReport] = useState<ProjectAggregateDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [toast, setToast] = useState<Toast>(null);
  const [activeTab, setActiveTab] = useState<"matrix" | "report">("matrix");

  // Week navigation — start on current week
  const [currentWeekMonday, setCurrentWeekMonday] = useState(() =>
    getMondayOfDate(new Date())
  );

  // Log-hours dialog
  const [isLogOpen, setIsLogOpen] = useState(false);
  const [logDate, setLogDate] = useState("");
  const [logProjectId, setLogProjectId] = useState("");
  const [logTaskId, setLogTaskId] = useState("");
  const [logHours, setLogHours] = useState("");
  const [logNotes, setLogNotes] = useState("");
  const [logSubmitting, setLogSubmitting] = useState(false);

  // Project / Task creation dialogs (admin — TIMESHEET.MANAGE_PROJECTS)
  const [isProjectOpen, setIsProjectOpen] = useState(false);
  const [newProjectName, setNewProjectName] = useState("");
  const [newProjectCustomer, setNewProjectCustomer] = useState("");
  const [isTaskOpen, setIsTaskOpen] = useState(false);
  const [taskProjectId, setTaskProjectId] = useState("");
  const [newTaskName, setNewTaskName] = useState("");
  const [newTaskBillable, setNewTaskBillable] = useState(true);
  const [newTaskRate, setNewTaskRate] = useState("0");
  const [adminSubmitting, setAdminSubmitting] = useState(false);

  // Report date range
  const [reportStart, setReportStart] = useState(() => {
    const d = new Date();
    d.setDate(1);
    return formatDate(d);
  });
  const [reportEnd, setReportEnd] = useState(() => formatDate(new Date()));
  const [reportLoading, setReportLoading] = useState(false);

  const canTimesheet = (bits: number): boolean =>
    session ? (session.timesheet_clearance & bits) === bits : false;

  const weekDates = useMemo(() => getWeekDates(currentWeekMonday), [currentWeekMonday]);

  const weekRangeString = useMemo(() => {
    const s = weekDates[0];
    const e = weekDates[6];
    return `${s.toLocaleDateString("default", { month: "short", day: "numeric" })} – ${e.toLocaleDateString("default", { month: "short", day: "numeric", year: "numeric" })}`;
  }, [weekDates]);

  const isEditable = useMemo(() => isCurrentWeekOrFuture(currentWeekMonday), [currentWeekMonday]);

  // ── load ──────────────────────────────────────────────────────────────────

  const loadWeekData = async () => {
    setLoading(true);
    try {
      const startStr = formatDate(weekDates[0]);
      const endStr = formatDate(weekDates[6]);
      const [projs, ents] = await Promise.all([
        transport.getMyProjects(),
        transport.getMyTimesheetEntries(startStr, endStr),
      ]);
      setProjects(projs);
      setEntries(ents);
      if (logProjectId === "" && projs.length > 0) {
        setLogProjectId(String(projs[0].id));
        if (projs[0].tasks.length > 0) setLogTaskId(String(projs[0].tasks[0].id));
      }
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadWeekData().catch((e: Error) => setToast({ kind: "err", text: e.message }));
  }, [currentWeekMonday]);

  const loadReport = async () => {
    setReportLoading(true);
    try {
      const data = await transport.getBillableReport(reportStart, reportEnd);
      setReport(data);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setReportLoading(false);
    }
  };

  useEffect(() => {
    if (activeTab === "report") {
      loadReport().catch((e: Error) => setToast({ kind: "err", text: e.message }));
    }
  }, [activeTab]);

  // ── derived data ──────────────────────────────────────────────────────────

  // Map dateString → list of entries
  const entriesByDate = useMemo(() => {
    const map = new Map<string, TimesheetEntryDto[]>();
    entries.forEach((e) => {
      const list = map.get(e.date_string) ?? [];
      list.push(e);
      map.set(e.date_string, list);
    });
    return map;
  }, [entries]);

  // Hours per day
  const hoursByDate = useMemo(() => {
    const map = new Map<string, number>();
    entries.forEach((e) => {
      map.set(e.date_string, (map.get(e.date_string) ?? 0) + e.hours);
    });
    return map;
  }, [entries]);

  const kpis = useMemo(() => {
    const totalHours = entries.reduce((s, e) => s + e.hours, 0);
    const billableHours = entries
      .filter((e) => {
        const proj = projects.find((p) => p.id === e.project_id);
        const task = proj?.tasks.find((t) => t.id === e.task_id);
        return task?.is_billable ?? false;
      })
      .reduce((s, e) => s + e.hours, 0);
    const dailyAvg = entries.length > 0 ? totalHours / 7 : 0;
    const billablePct = totalHours > 0 ? (billableHours / totalHours) * 100 : 0;
    return { totalHours, billableHours, dailyAvg, billablePct };
  }, [entries, projects]);

  const reportTotals = useMemo(() => ({
    totalHours: report.reduce((s, r) => s + r.total_hours, 0),
    totalCost: report.reduce((s, r) => s + r.total_cost, 0),
    billableHours: report.filter((r) => r.is_billable).reduce((s, r) => s + r.total_hours, 0),
  }), [report]);

  // ── handlers ──────────────────────────────────────────────────────────────

  const openLogDialog = (dateStr: string) => {
    setLogDate(dateStr);
    setLogHours("");
    setLogNotes("");
    const firstProj = projects[0];
    if (firstProj) {
      setLogProjectId(String(firstProj.id));
      setLogTaskId(String(firstProj.tasks[0]?.id ?? ""));
    }
    setIsLogOpen(true);
  };

  const handleProjectChange = (projId: string) => {
    setLogProjectId(projId);
    const proj = projects.find((p) => String(p.id) === projId);
    setLogTaskId(String(proj?.tasks[0]?.id ?? ""));
  };

  const handleSubmitEntry = async (e: React.FormEvent) => {
    e.preventDefault();
    const hrs = parseFloat(logHours);
    if (!logTaskId || isNaN(hrs) || hrs <= 0 || hrs > 24) {
      setToast({ kind: "err", text: "Hours must be between 0.1 and 24." });
      return;
    }
    // client-side daily cap check
    const existingHours = hoursByDate.get(logDate) ?? 0;
    if (existingHours + hrs > 24) {
      setToast({ kind: "err", text: `Adding ${hrs}h would exceed the 24h/day cap (${(24 - existingHours).toFixed(1)}h remaining).` });
      return;
    }
    setLogSubmitting(true);
    setToast(null);
    try {
      const req: SubmitTimesheetEntry = {
        task_id: BigInt(logTaskId),
        date_string: logDate,
        hours: hrs,
        notes: logNotes.trim() || null,
      };
      const msg = await transport.submitTimesheetEntry(req);
      setToast({ kind: "ok", text: msg });
      setIsLogOpen(false);
      await loadWeekData();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    } finally {
      setLogSubmitting(false);
    }
  };

  const canManageProjects = canTimesheet(TIMESHEET.MANAGE_PROJECTS);

  const openTaskDialog = (projectId: string) => {
    setTaskProjectId(projectId || (projects[0] ? String(projects[0].id) : ""));
    setNewTaskName("");
    setNewTaskBillable(true);
    setNewTaskRate("0");
    setIsTaskOpen(true);
  };

  const handleCreateProject = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newProjectName.trim() || !newProjectCustomer.trim()) {
      setToast({ kind: "err", text: "Project name and customer are required." });
      return;
    }
    setAdminSubmitting(true);
    setToast(null);
    try {
      await transport.createProject(newProjectName.trim(), newProjectCustomer.trim());
      setToast({ kind: "ok", text: `Project "${newProjectName.trim()}" created.` });
      setIsProjectOpen(false);
      setNewProjectName("");
      setNewProjectCustomer("");
      await loadWeekData();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    } finally {
      setAdminSubmitting(false);
    }
  };

  const handleCreateTask = async (e: React.FormEvent) => {
    e.preventDefault();
    const rate = parseFloat(newTaskRate);
    if (!taskProjectId || !newTaskName.trim()) {
      setToast({ kind: "err", text: "Project and task name are required." });
      return;
    }
    if (isNaN(rate) || rate < 0) {
      setToast({ kind: "err", text: "Billing rate must be a non-negative number." });
      return;
    }
    setAdminSubmitting(true);
    setToast(null);
    try {
      await transport.createTask(taskProjectId, newTaskName.trim(), newTaskBillable, rate);
      setToast({ kind: "ok", text: `Task "${newTaskName.trim()}" created.` });
      setIsTaskOpen(false);
      await loadWeekData();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    } finally {
      setAdminSubmitting(false);
    }
  };

  const navigateWeeks = (n: number) => {
    setCurrentWeekMonday((prev) => {
      const next = new Date(prev);
      next.setDate(prev.getDate() + n * 7);
      return next;
    });
  };

  // ── styles ────────────────────────────────────────────────────────────────

  const fieldClass =
    "w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-[14px] text-ink " +
    "placeholder:text-faint outline-none transition focus:border-cyan/60 " +
    "disabled:opacity-45 disabled:cursor-not-allowed";

  // ── render ────────────────────────────────────────────────────────────────

  if (loading && entries.length === 0 && projects.length === 0) {
    return (
      <div className="glass rounded-2xl p-6 text-dim text-sm animate-pulse">
        Loading timesheet data through the secure vault…
      </div>
    );
  }

  const selectedProjectTasks =
    projects.find((p) => String(p.id) === logProjectId)?.tasks ?? [];

  return (
    <div className="max-w-[1200px] space-y-6">
      {/* Toast HUD */}
      <ToastBox toast={toast} />

      {/* KPI row */}
      <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
        <KpiTile
          label="Total Hours This Week"
          value={`${kpis.totalHours.toFixed(1)}h`}
          tone="cyan"
          aux={<span className="text-[10px] font-mono text-faint">Across all projects & tasks</span>}
        />
        <KpiTile
          label="Billable Hours"
          value={`${kpis.billableHours.toFixed(1)}h`}
          tone="mint"
          aux={<span className="text-[10px] font-mono text-faint">{kpis.billablePct.toFixed(0)}% of total</span>}
        />
        <KpiTile
          label="Daily Average"
          value={`${kpis.dailyAvg.toFixed(1)}h`}
          tone="violet"
          aux={<span className="text-[10px] font-mono text-faint">This week (Mon–Sun)</span>}
        />
        <KpiTile
          label="Capacity Status"
          value={isEditable ? "Open" : "Locked"}
          tone={isEditable ? "mint" : "amber"}
          aux={
            <span className="text-[10px] font-mono text-faint">
              {isEditable ? "Current week — entries accepted" : "Historical week — read-only"}
            </span>
          }
        />
      </div>

      {/* Tab toggle */}
      <div className="flex gap-2">
        <button
          type="button"
          id="tab-matrix"
          onClick={() => setActiveTab("matrix")}
          className={`px-4 py-2 rounded-xl text-[13px] font-semibold border transition ${
            activeTab === "matrix"
              ? "border-cyan/50 bg-cyan/10 text-cyan"
              : "border-line bg-glass text-faint hover:bg-glasshi/20"
          }`}
        >
          Weekly Matrix
        </button>
        <button
          type="button"
          id="tab-report"
          onClick={() => setActiveTab("report")}
          className={`px-4 py-2 rounded-xl text-[13px] font-semibold border transition ${
            activeTab === "report"
              ? "border-violet/50 bg-violet/10 text-violet"
              : "border-line bg-glass text-faint hover:bg-glasshi/20"
          }`}
        >
          Billable Report
        </button>
      </div>

      {/* ── MATRIX TAB ──────────────────────────────────────────────────────── */}
      {activeTab === "matrix" && (
        <div className="grid grid-cols-1 lg:grid-cols-4 gap-6">
          {/* Projects sidebar */}
          <div className="lg:col-span-1 space-y-4">
            <GlassCard className="p-5 space-y-4">
              <div className="flex items-center justify-between">
                <div className="font-display text-[15px] font-semibold">My Projects</div>
                {canManageProjects && (
                  <AuroraButton
                    onClick={() => setIsProjectOpen(true)}
                    className="px-3 py-1.5 text-[11px] text-void font-semibold"
                  >
                    + Project
                  </AuroraButton>
                )}
              </div>
              {projects.length === 0 ? (
                <p className="text-[12px] text-faint">No project allocations found.</p>
              ) : (
                <div className="space-y-3">
                  {projects.map((proj) => (
                    <div
                      key={proj.id}
                      className="border border-line rounded-xl p-3 bg-glass/10 space-y-2"
                    >
                      <div className="flex items-center justify-between gap-2">
                        <div className="font-semibold text-[13px] text-ink">{proj.name}</div>
                        {canManageProjects && (
                          <GhostButton
                            onClick={() => openTaskDialog(String(proj.id))}
                            className="px-2 py-0.5 text-[10px] shrink-0"
                          >
                            + Task
                          </GhostButton>
                        )}
                      </div>
                      {proj.customer_name && (
                        <div className="text-[10px] font-mono text-faint">{proj.customer_name}</div>
                      )}
                      <div className="flex flex-wrap gap-1.5 mt-1">
                        {proj.tasks.map((task) => (
                          <span
                            key={task.id}
                            className={`text-[10px] font-mono px-2 py-0.5 rounded-full border ${
                              task.is_billable
                                ? "border-mint/40 bg-mint/10 text-mint"
                                : "border-line bg-glass text-faint"
                            }`}
                          >
                            {task.name}
                            {task.is_billable && " $"}
                          </span>
                        ))}
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </GlassCard>
          </div>

          {/* Weekly matrix */}
          <div className="lg:col-span-3 space-y-6">
            <GlassCard className="p-5 space-y-4">
              {/* Header */}
              <div className="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-4">
                <div>
                  <div className="font-display text-[16px] font-semibold">Weekly Timesheet Matrix</div>
                  <div className="text-[12px] text-faint mt-0.5">
                    24h/day cap enforced · Historical weeks are locked
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <span className="font-mono text-[13px] text-cyan font-semibold mr-2">
                    {weekRangeString}
                  </span>
                  <GhostButton onClick={() => navigateWeeks(-1)} className="px-2.5 py-1.5 text-[12px]">
                    ◀ Prev
                  </GhostButton>
                  <GhostButton onClick={() => navigateWeeks(1)} className="px-2.5 py-1.5 text-[12px]">
                    Next ▶
                  </GhostButton>
                </div>
              </div>

              {/* Grid */}
              <div className="border border-line rounded-xl overflow-hidden bg-glass/5">
                {/* Header row */}
                <div className="grid grid-cols-8 border-b border-line bg-glasshi/30 py-3 text-[11px] font-mono font-semibold text-faint">
                  <div className="pl-4 col-span-1 flex items-center">PROJECT / TASK</div>
                  {weekDates.map((d, idx) => {
                    const dateStr = formatDate(d);
                    const dayHours = hoursByDate.get(dateStr) ?? 0;
                    const isToday = formatDate(new Date()) === dateStr;
                    return (
                      <div key={idx} className="col-span-1 text-center flex flex-col items-center gap-0.5 py-0.5">
                        <span className={`text-[10px] tracking-wider ${isToday ? "text-cyan" : "text-faint"}`}>
                          {DAY_LABELS[idx]}
                        </span>
                        <span className={`text-[15px] font-semibold font-mono ${isToday ? "text-cyan" : ""}`}>
                          {d.getDate()}
                        </span>
                        {dayHours > 0 && (
                          <span
                            className={`text-[9px] font-mono px-1.5 py-0.5 rounded-full ${
                              dayHours >= 8
                                ? "bg-mint/15 text-mint border border-mint/30"
                                : "bg-glasshi text-dim"
                            }`}
                          >
                            {dayHours.toFixed(1)}h
                          </span>
                        )}
                      </div>
                    );
                  })}
                </div>

                {/* Entry rows — grouped by project */}
                <div className="divide-y divide-line">
                  {projects.length === 0 ? (
                    <div className="p-6 text-center text-[13px] text-faint">
                      No project allocations. Contact your HR administrator.
                    </div>
                  ) : (
                    projects.map((proj) =>
                      proj.tasks.map((task) => {
                        return (
                          <div
                            key={`${proj.id}-${task.id}`}
                            className="grid grid-cols-8 py-2 items-center hover:bg-glasshi/10 transition"
                          >
                            {/* Label cell */}
                            <div className="col-span-1 pl-4 pr-2 min-w-0">
                              <div className="font-semibold text-[12px] text-ink truncate" title={proj.name}>
                                {proj.name}
                              </div>
                              <div className="flex items-center gap-1.5 mt-0.5">
                                <span className="text-[10px] text-faint font-mono truncate">{task.name}</span>
                                {task.is_billable && (
                                  <span className="text-[8px] font-mono text-mint border border-mint/30 px-1 rounded">$</span>
                                )}
                              </div>
                            </div>

                            {/* Day cells */}
                            {weekDates.map((date) => {
                              const dateStr = formatDate(date);
                              const dayEntries = (entriesByDate.get(dateStr) ?? []).filter(
                                (e) => e.task_id === task.id && e.project_id === proj.id
                              );
                              const dayHours = dayEntries.reduce((s, e) => s + e.hours, 0);
                              const canLog = canTimesheet(TIMESHEET.LOG_HOURS) && isEditable;

                              return (
                                <div key={dateStr} className="col-span-1 px-1 flex justify-center">
                                  <button
                                    type="button"
                                    id={`cell-${proj.id}-${task.id}-${dateStr}`}
                                    disabled={!canLog}
                                    onClick={() => openLogDialog(dateStr)}
                                    className={`w-full py-2 px-1 rounded-xl border flex flex-col items-center justify-center text-center transition ${
                                      dayHours > 0
                                        ? task.is_billable
                                          ? "border-mint/35 bg-mint/10 text-mint cursor-pointer active:scale-95"
                                          : "border-cyan/35 bg-cyan/10 text-cyan cursor-pointer active:scale-95"
                                        : canLog
                                        ? "border-line bg-transparent text-faint hover:bg-glasshi/30 cursor-pointer"
                                        : "border-line bg-transparent text-faint cursor-default opacity-50"
                                    }`}
                                  >
                                    {dayHours > 0 ? (
                                      <span className="text-[13px] font-semibold font-mono">
                                        {dayHours.toFixed(1)}h
                                      </span>
                                    ) : canLog ? (
                                      <span className="text-[16px] opacity-30">+</span>
                                    ) : (
                                      <span className="text-[10px] opacity-20">–</span>
                                    )}
                                  </button>
                                </div>
                              );
                            })}
                          </div>
                        );
                      })
                    )
                  )}
                </div>

                {/* Footer totals row */}
                <div className="grid grid-cols-8 border-t border-line bg-glasshi/20 py-2.5 text-[11px] font-mono">
                  <div className="col-span-1 pl-4 text-faint font-semibold">DAILY TOTAL</div>
                  {weekDates.map((d) => {
                    const dateStr = formatDate(d);
                    const hours = hoursByDate.get(dateStr) ?? 0;
                    return (
                      <div key={dateStr} className="col-span-1 text-center">
                        <span
                          className={`font-semibold ${
                            hours > 24
                              ? "text-rose"
                              : hours >= 8
                              ? "text-mint"
                              : hours > 0
                              ? "text-cyan"
                              : "text-faint"
                          }`}
                        >
                          {hours > 0 ? `${hours.toFixed(1)}h` : "—"}
                        </span>
                      </div>
                    );
                  })}
                </div>
              </div>

              {/* Legend */}
              <div className="flex gap-4 flex-wrap text-[11.5px] text-dim font-mono pt-2 border-t border-line">
                <div className="flex items-center gap-1.5">
                  <span className="w-2.5 h-2.5 rounded bg-mint/10 border border-mint/35" /> Billable
                </div>
                <div className="flex items-center gap-1.5">
                  <span className="w-2.5 h-2.5 rounded bg-cyan/10 border border-cyan/35" /> Non-Billable
                </div>
                <div className="flex items-center gap-1.5">
                  <span className="w-2.5 h-2.5 rounded border border-line" /> No Entry
                </div>
                {!isEditable && (
                  <div className="flex items-center gap-1.5 text-amber">
                    <span className="w-2.5 h-2.5 rounded bg-amber/10 border border-amber/35" /> Locked (historical)
                  </div>
                )}
              </div>
            </GlassCard>
          </div>
        </div>
      )}

      {/* ── REPORT TAB ──────────────────────────────────────────────────────── */}
      {activeTab === "report" && (
        <div className="space-y-6">
          {/* Date range controls */}
          <GlassCard className="p-5">
            <div className="flex flex-col sm:flex-row sm:items-end gap-4">
              <div className="flex-1 space-y-1.5">
                <label className="text-[11px] font-mono tracking-wider text-faint block">FROM</label>
                <input
                  type="date"
                  id="report-start-date"
                  className={fieldClass}
                  value={reportStart}
                  onChange={(e) => setReportStart(e.target.value)}
                />
              </div>
              <div className="flex-1 space-y-1.5">
                <label className="text-[11px] font-mono tracking-wider text-faint block">TO</label>
                <input
                  type="date"
                  id="report-end-date"
                  className={fieldClass}
                  value={reportEnd}
                  onChange={(e) => setReportEnd(e.target.value)}
                />
              </div>
              <AuroraButton
                onClick={loadReport}
                disabled={reportLoading}
                className="px-5 py-2 text-void font-semibold"
              >
                {reportLoading ? "Generating…" : "Generate Report"}
              </AuroraButton>
            </div>
          </GlassCard>

          {/* Summary KPIs */}
          <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
            <KpiTile
              label="Total Hours"
              value={`${reportTotals.totalHours.toFixed(1)}h`}
              tone="cyan"
              aux={<span className="text-[10px] font-mono text-faint">All projects in range</span>}
            />
            <KpiTile
              label="Billable Hours"
              value={`${reportTotals.billableHours.toFixed(1)}h`}
              tone="mint"
              aux={<span className="text-[10px] font-mono text-faint">Invoice-ready capacity</span>}
            />
            {canTimesheet(TIMESHEET.EXPORT_FINANCIALS) && (
              <KpiTile
                label="Billing Value"
                value={`$${reportTotals.totalCost.toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`}
                tone="violet"
                aux={<span className="text-[10px] font-mono text-faint">At configured billing rates</span>}
              />
            )}
          </div>

          {/* Project breakdown table */}
          <GlassCard className="p-5 space-y-4">
            <div className="font-display text-[15px] font-semibold">Project Breakdown</div>
            {report.length === 0 ? (
              <p className="text-[13px] text-faint">
                No timesheet entries in the selected range. Click "Generate Report" after setting dates.
              </p>
            ) : (
              <div className="border border-line rounded-xl overflow-hidden">
                {/* Table header */}
                <div className="grid grid-cols-5 bg-glasshi/30 border-b border-line px-4 py-2.5 text-[11px] font-mono font-semibold text-faint">
                  <div className="col-span-2">PROJECT</div>
                  <div className="text-right">HOURS</div>
                  <div className="text-right">BILLABLE</div>
                  {canTimesheet(TIMESHEET.EXPORT_FINANCIALS) && (
                    <div className="text-right">COST</div>
                  )}
                </div>
                {/* Rows */}
                <div className="divide-y divide-line">
                  {report.map((r) => (
                    <div
                      key={r.project_id}
                      className="grid grid-cols-5 px-4 py-3 hover:bg-glasshi/10 transition items-center"
                    >
                      <div className="col-span-2">
                        <div className="font-semibold text-[13px] text-ink">{r.project_name}</div>
                        {r.customer_name && (
                          <div className="text-[10px] font-mono text-faint mt-0.5">{r.customer_name}</div>
                        )}
                      </div>
                      <div className="text-right font-mono text-[13px] text-cyan">
                        {r.total_hours.toFixed(1)}h
                      </div>
                      <div className="text-right">
                        {r.is_billable ? (
                          <Chip tone="mint">Billable</Chip>
                        ) : (
                          <Chip tone="dim">Internal</Chip>
                        )}
                      </div>
                      {canTimesheet(TIMESHEET.EXPORT_FINANCIALS) && (
                        <div className="text-right font-mono text-[13px] text-violet">
                          ${r.total_cost.toLocaleString("en-US", { minimumFractionDigits: 2 })}
                        </div>
                      )}
                    </div>
                  ))}
                </div>
                {/* Totals footer */}
                <div className="grid grid-cols-5 px-4 py-2.5 border-t border-line bg-glasshi/20 text-[12px] font-mono font-semibold">
                  <div className="col-span-2 text-faint">TOTAL</div>
                  <div className="text-right text-cyan">{reportTotals.totalHours.toFixed(1)}h</div>
                  <div className="text-right text-mint">{reportTotals.billableHours.toFixed(1)}h</div>
                  {canTimesheet(TIMESHEET.EXPORT_FINANCIALS) && (
                    <div className="text-right text-violet">
                      ${reportTotals.totalCost.toLocaleString("en-US", { minimumFractionDigits: 2 })}
                    </div>
                  )}
                </div>
              </div>
            )}
          </GlassCard>
        </div>
      )}

      {/* ── Dialog: Log Hours ────────────────────────────────────────────────── */}
      {isLogOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-void/60 backdrop-blur-sm p-4 animate-fade-in">
          <GlassCard className="w-full max-w-[480px] p-6 space-y-4 border border-line bg-void/80 shadow-2xl">
            <div className="flex items-center justify-between">
              <div className="font-display text-[17px] font-semibold">Log Hours</div>
              <button
                type="button"
                className="text-faint hover:text-ink transition font-mono text-[18px]"
                onClick={() => setIsLogOpen(false)}
              >
                ×
              </button>
            </div>

            {/* Date badge */}
            <div className="bg-glasshi rounded-xl px-4 py-2.5 border border-line flex items-center justify-between">
              <span className="text-[12px] text-faint">Date</span>
              <span className="font-mono text-[14px] text-cyan font-semibold">{logDate}</span>
            </div>

            {/* Remaining capacity */}
            {(() => {
              const used = hoursByDate.get(logDate) ?? 0;
              const remaining = 24 - used;
              return (
                <div className="text-[11.5px] font-mono text-faint flex justify-between px-1">
                  <span>Hours used today: <span className="text-ink font-semibold">{used.toFixed(1)}h</span></span>
                  <span>Remaining: <span className={remaining < 4 ? "text-amber" : "text-mint"}>{remaining.toFixed(1)}h</span></span>
                </div>
              );
            })()}

            <form onSubmit={handleSubmitEntry} className="space-y-4">
              {/* Project */}
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">PROJECT</span>
                <select
                  id="log-project-select"
                  className={fieldClass}
                  value={logProjectId}
                  onChange={(e) => handleProjectChange(e.target.value)}
                  required
                >
                  {projects.map((p) => (
                    <option key={String(p.id)} value={String(p.id)}>{p.name} {p.customer_name ? `(${p.customer_name})` : ""}</option>
                  ))}
                </select>
              </label>

              {/* Task */}
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">TASK</span>
                <select
                  id="log-task-select"
                  className={fieldClass}
                  value={logTaskId}
                  onChange={(e) => setLogTaskId(e.target.value)}
                  required
                >
                  {selectedProjectTasks.map((t) => (
                    <option key={String(t.id)} value={String(t.id)}>
                      {t.name} {t.is_billable ? "($)" : ""}
                    </option>
                  ))}
                </select>
              </label>

              {/* Hours */}
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">HOURS (0.1 – 24)</span>
                <input
                  type="number"
                  id="log-hours-input"
                  className={fieldClass}
                  placeholder="e.g. 2.5"
                  value={logHours}
                  onChange={(e) => setLogHours(e.target.value)}
                  step="0.1"
                  min="0.1"
                  max="24"
                  required
                />
              </label>

              {/* Notes */}
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">NOTES (optional)</span>
                <textarea
                  id="log-notes-input"
                  className={`${fieldClass} resize-none`}
                  placeholder="Brief description of work done…"
                  value={logNotes}
                  onChange={(e) => setLogNotes(e.target.value)}
                  maxLength={500}
                  rows={3}
                />
              </label>

              <div className="flex justify-end gap-3 pt-3 border-t border-line">
                <GhostButton onClick={() => setIsLogOpen(false)} className="px-4 py-2">
                  Cancel
                </GhostButton>
                <AuroraButton
                  type="submit"
                  disabled={logSubmitting || projects.length === 0}
                  className="px-4 py-2 text-void font-semibold"
                >
                  {logSubmitting ? "Logging…" : "Log Hours"}
                </AuroraButton>
              </div>
            </form>
          </GlassCard>
        </div>
      )}

      {/* ── Dialog: Create Project (admin) ───────────────────────────────────── */}
      {isProjectOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-void/60 backdrop-blur-sm p-4 animate-fade-in">
          <GlassCard className="w-full max-w-[460px] p-6 space-y-4 border border-line bg-void/80 shadow-2xl">
            <div className="flex items-center justify-between">
              <div className="font-display text-[17px] font-semibold">Create Project</div>
              <button type="button" className="text-faint hover:text-ink transition font-mono text-[18px]" onClick={() => setIsProjectOpen(false)}>×</button>
            </div>
            <form onSubmit={handleCreateProject} className="space-y-4">
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">PROJECT NAME</span>
                <input id="new-project-name" className={fieldClass} placeholder="e.g. Apollo Rebuild" value={newProjectName} onChange={(e) => setNewProjectName(e.target.value)} required />
              </label>
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">CUSTOMER</span>
                <input id="new-project-customer" className={fieldClass} placeholder="e.g. Acme Corp" value={newProjectCustomer} onChange={(e) => setNewProjectCustomer(e.target.value)} required />
              </label>
              <div className="flex justify-end gap-3 pt-3 border-t border-line">
                <GhostButton onClick={() => setIsProjectOpen(false)} className="px-4 py-2">Cancel</GhostButton>
                <AuroraButton type="submit" disabled={adminSubmitting} className="px-4 py-2 text-void font-semibold">
                  {adminSubmitting ? "Creating…" : "Create Project"}
                </AuroraButton>
              </div>
            </form>
          </GlassCard>
        </div>
      )}

      {/* ── Dialog: Create Task (admin) ──────────────────────────────────────── */}
      {isTaskOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-void/60 backdrop-blur-sm p-4 animate-fade-in">
          <GlassCard className="w-full max-w-[460px] p-6 space-y-4 border border-line bg-void/80 shadow-2xl">
            <div className="flex items-center justify-between">
              <div className="font-display text-[17px] font-semibold">Create Task</div>
              <button type="button" className="text-faint hover:text-ink transition font-mono text-[18px]" onClick={() => setIsTaskOpen(false)}>×</button>
            </div>
            <form onSubmit={handleCreateTask} className="space-y-4">
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">PROJECT</span>
                <select id="new-task-project" className={fieldClass} value={taskProjectId} onChange={(e) => setTaskProjectId(e.target.value)} required>
                  {projects.map((p) => (
                    <option key={String(p.id)} value={String(p.id)}>{p.name}</option>
                  ))}
                </select>
              </label>
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">TASK NAME</span>
                <input id="new-task-name" className={fieldClass} placeholder="e.g. API integration" value={newTaskName} onChange={(e) => setNewTaskName(e.target.value)} required />
              </label>
              <div className="grid grid-cols-2 gap-3 items-end">
                <label className="flex items-center gap-2 text-[13px] text-dim">
                  <input type="checkbox" checked={newTaskBillable} onChange={(e) => setNewTaskBillable(e.target.checked)} className="accent-cyan" />
                  Billable
                </label>
                <label className="block space-y-1.5">
                  <span className="text-[11px] font-mono tracking-wider text-faint">RATE ($/h)</span>
                  <input type="number" id="new-task-rate" className={fieldClass} min="0" step="0.01" value={newTaskRate} onChange={(e) => setNewTaskRate(e.target.value)} />
                </label>
              </div>
              <div className="flex justify-end gap-3 pt-3 border-t border-line">
                <GhostButton onClick={() => setIsTaskOpen(false)} className="px-4 py-2">Cancel</GhostButton>
                <AuroraButton type="submit" disabled={adminSubmitting || projects.length === 0} className="px-4 py-2 text-void font-semibold">
                  {adminSubmitting ? "Creating…" : "Create Task"}
                </AuroraButton>
              </div>
            </form>
          </GlassCard>
        </div>
      )}
    </div>
  );
}
