import { useEffect, useState } from "react";
import {
  AuroraButton,
  Chip,
  GlassCard,
  GhostButton,
  KpiTile,
  ToastBox,
  type Toast,
} from "../../components/ui";
import { transport } from "../../lib/transport";
import type { ManagedProjectDto, ManagedTaskDto, AllocationMemberDto, ChecklistItemDto } from "../../types";

/**
 * Project & Task Admin — create/manage projects, their tasks (with billing),
 * employee allocations, and per-task checklists. Manager surface
 * (TimesheetClearance::MANAGE_PROJECTS). Every mutation is ACID + audited.
 */
export function ProjectAdminView() {
  const [projects, setProjects] = useState<ManagedProjectDto[]>([]);
  const [toast, setToast] = useState<Toast>(null);
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);

  // Project form
  const [showProjForm, setShowProjForm] = useState(false);
  const [editingProj, setEditingProj] = useState<ManagedProjectDto | null>(null);
  const [pName, setPName] = useState("");
  const [pCustomer, setPCustomer] = useState("");

  // Task form
  const [showTaskForm, setShowTaskForm] = useState(false);
  const [editingTask, setEditingTask] = useState<ManagedTaskDto | null>(null);
  const [tName, setTName] = useState("");
  const [tBillable, setTBillable] = useState(true);
  const [tRate, setTRate] = useState("0");

  // Allocations + checklists (lazy per selection/expansion)
  const [roster, setRoster] = useState<AllocationMemberDto[] | null>(null);
  const [expandedTask, setExpandedTask] = useState<string | null>(null);
  const [checklist, setChecklist] = useState<ChecklistItemDto[]>([]);
  const [newItem, setNewItem] = useState("");

  const inputCls =
    "w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/50";

  const load = async () => {
    setLoading(true);
    try {
      const data = await transport.getManagedProjects();
      setProjects(data);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load().catch(() => {});
  }, []);

  const selected = projects.find((p) => p.id.toString() === selectedId) ?? null;

  // ── Projects ──
  const openCreateProj = () => {
    setEditingProj(null);
    setPName("");
    setPCustomer("");
    setShowProjForm(true);
  };
  const openEditProj = (p: ManagedProjectDto) => {
    setEditingProj(p);
    setPName(p.name);
    setPCustomer(p.customer_name);
    setShowProjForm(true);
  };
  const submitProj = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!pName.trim() || !pCustomer.trim()) {
      setToast({ kind: "err", text: "Project name and customer are required." });
      return;
    }
    setBusy("proj-form");
    setToast(null);
    try {
      if (editingProj) {
        await transport.updateProject(editingProj.id, pName.trim(), pCustomer.trim());
        setToast({ kind: "ok", text: "Project updated." });
      } else {
        await transport.createProject(pName.trim(), pCustomer.trim());
        setToast({ kind: "ok", text: "Project created." });
      }
      setShowProjForm(false);
      await load();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    } finally {
      setBusy(null);
    }
  };
  const deleteProj = async (p: ManagedProjectDto) => {
    if (!confirm(`Delete project "${p.name}"?`)) return;
    setBusy(`del-proj-${p.id}`);
    try {
      await transport.deleteProject(p.id);
      if (selectedId === p.id.toString()) setSelectedId(null);
      setToast({ kind: "ok", text: "Project deleted." });
      await load();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    } finally {
      setBusy(null);
    }
  };

  // ── Tasks ──
  const openCreateTask = () => {
    setEditingTask(null);
    setTName("");
    setTBillable(true);
    setTRate("0");
    setShowTaskForm(true);
  };
  const openEditTask = (t: ManagedTaskDto) => {
    setEditingTask(t);
    setTName(t.name);
    setTBillable(t.is_billable);
    setTRate(String(t.billing_rate));
    setShowTaskForm(true);
  };
  const submitTask = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selected) return;
    if (!tName.trim()) {
      setToast({ kind: "err", text: "Task name is required." });
      return;
    }
    const rate = Number(tRate);
    if (Number.isNaN(rate) || rate < 0) {
      setToast({ kind: "err", text: "Billing rate must be non-negative." });
      return;
    }
    setBusy("task-form");
    setToast(null);
    try {
      if (editingTask) {
        await transport.updateTask(editingTask.id, tName.trim(), tBillable, rate);
        setToast({ kind: "ok", text: "Task updated." });
      } else {
        await transport.createTask(selected.id, tName.trim(), tBillable, rate);
        setToast({ kind: "ok", text: "Task created." });
      }
      setShowTaskForm(false);
      await load();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    } finally {
      setBusy(null);
    }
  };
  const deleteTask = async (t: ManagedTaskDto) => {
    if (!confirm(`Delete task "${t.name}"?`)) return;
    setBusy(`del-task-${t.id}`);
    try {
      await transport.deleteTask(t.id);
      setToast({ kind: "ok", text: "Task deleted." });
      await load();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    } finally {
      setBusy(null);
    }
  };

  // ── Allocations ──
  const loadRoster = async (projectId: string) => {
    setRoster(null);
    try {
      const r = await transport.getProjectRoster(projectId);
      setRoster(r);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    }
  };
  const toggleAllocation = async (m: AllocationMemberDto) => {
    if (!selected) return;
    setBusy(`alloc-${m.employee_id}`);
    try {
      await transport.setProjectAllocation(selected.id, m.employee_id, !m.allocated);
      await loadRoster(selected.id.toString());
      await load();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    } finally {
      setBusy(null);
    }
  };

  // ── Checklists ──
  const toggleExpand = async (t: ManagedTaskDto) => {
    const tid = t.id.toString();
    if (expandedTask === tid) {
      setExpandedTask(null);
      return;
    }
    setExpandedTask(tid);
    setChecklist([]);
    setNewItem("");
    try {
      setChecklist(await transport.getTaskChecklist(t.id));
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    }
  };
  const addItem = async (taskId: string | bigint) => {
    if (!newItem.trim()) return;
    setBusy("add-item");
    try {
      await transport.addChecklistItem(taskId, newItem.trim());
      setNewItem("");
      setChecklist(await transport.getTaskChecklist(taskId));
      await load();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    } finally {
      setBusy(null);
    }
  };
  const toggleItem = async (item: ChecklistItemDto, taskId: string | bigint) => {
    try {
      await transport.toggleChecklistItem(item.id, !item.is_done);
      setChecklist(await transport.getTaskChecklist(taskId));
      await load();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    }
  };
  const deleteItem = async (item: ChecklistItemDto, taskId: string | bigint) => {
    try {
      await transport.deleteChecklistItem(item.id);
      setChecklist(await transport.getTaskChecklist(taskId));
      await load();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    }
  };

  const selectProject = (p: ManagedProjectDto) => {
    setSelectedId(p.id.toString());
    setExpandedTask(null);
    setRoster(null);
    loadRoster(p.id.toString()).catch(() => {});
  };

  const totalTasks = projects.reduce((s, p) => s + p.tasks.length, 0);

  return (
    <div className="max-w-[1200px] space-y-6">
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="PROJECTS" value={String(projects.length)} aux={<Chip tone="cyan">Portfolio</Chip>} />
        <KpiTile label="TASKS" value={String(totalTasks)} aux={<Chip tone="mint">Tracked</Chip>} />
        <KpiTile
          label="ALLOCATIONS"
          value={String(projects.reduce((s, p) => s + Number(p.allocation_count), 0))}
          aux={<Chip tone="violet">Assigned</Chip>}
        />
      </div>

      <ToastBox toast={toast} />

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        {/* Projects list */}
        <GlassCard className="p-5 space-y-4 lg:col-span-1">
          <div className="flex items-center justify-between">
            <h3 className="font-display text-[15px] font-semibold">Projects</h3>
            <AuroraButton onClick={openCreateProj} className="h-8 px-3 text-xs">
              + New
            </AuroraButton>
          </div>
          {loading ? (
            <div className="text-sm text-dim p-2 animate-pulse">Loading…</div>
          ) : projects.length === 0 ? (
            <div className="text-sm text-dim p-2">No projects yet.</div>
          ) : (
            <div className="space-y-2">
              {projects.map((p) => (
                <div
                  key={p.id.toString()}
                  onClick={() => selectProject(p)}
                  className={`p-3 rounded-xl border cursor-pointer transition ${
                    selectedId === p.id.toString() ? "border-cyan/50 bg-cyan/5" : "border-line bg-glass hover:border-cyan/40"
                  }`}
                >
                  <div className="flex items-center justify-between">
                    <span className="font-display text-[13.5px] font-semibold">{p.name}</span>
                    <Chip tone="dim">{p.tasks.length} tasks</Chip>
                  </div>
                  <div className="text-[11.5px] text-faint mt-0.5">{p.customer_name}</div>
                  <div className="flex gap-2 mt-2" onClick={(e) => e.stopPropagation()}>
                    <GhostButton onClick={() => openEditProj(p)} className="h-7 px-2 text-[11px]">
                      Edit
                    </GhostButton>
                    <GhostButton
                      disabled={busy === `del-proj-${p.id}`}
                      onClick={() => deleteProj(p)}
                      className="h-7 px-2 text-[11px] text-rose hover:bg-rose/10"
                    >
                      Delete
                    </GhostButton>
                  </div>
                </div>
              ))}
            </div>
          )}
        </GlassCard>

        {/* Detail: tasks + checklists + allocations */}
        <div className="lg:col-span-2 space-y-6">
          {!selected ? (
            <GlassCard className="p-8 text-center text-dim text-sm">
              Select a project to manage its tasks, checklists, and allocations.
            </GlassCard>
          ) : (
            <>
              <GlassCard className="p-5 space-y-4">
                <div className="flex items-center justify-between">
                  <div>
                    <h3 className="font-display text-[15px] font-semibold">{selected.name} · Tasks</h3>
                    <p className="text-[11.5px] text-faint">Checklist-tracked deliverables.</p>
                  </div>
                  <AuroraButton onClick={openCreateTask} className="h-8 px-3 text-xs">
                    + Task
                  </AuroraButton>
                </div>

                {selected.tasks.length === 0 ? (
                  <div className="text-sm text-dim p-2">No tasks. Add one to begin.</div>
                ) : (
                  <div className="space-y-2">
                    {selected.tasks.map((t) => (
                      <div key={t.id.toString()} className="rounded-xl border border-line bg-glass">
                        <div className="flex items-center justify-between p-3">
                          <div className="space-y-0.5">
                            <div className="flex items-center gap-2">
                              <span className="font-display text-[13.5px] font-semibold">{t.name}</span>
                              <Chip tone={t.is_billable ? "mint" : "dim"}>
                                {t.is_billable ? `$${t.billing_rate}/h` : "non-billable"}
                              </Chip>
                              {Number(t.checklist_total) > 0 && (
                                <Chip tone="cyan">
                                  {Number(t.checklist_done)}/{Number(t.checklist_total)} done
                                </Chip>
                              )}
                            </div>
                          </div>
                          <div className="flex items-center gap-1.5">
                            <GhostButton onClick={() => toggleExpand(t)} className="h-7 px-2 text-[11px]">
                              {expandedTask === t.id.toString() ? "Hide" : "Checklist"}
                            </GhostButton>
                            <GhostButton onClick={() => openEditTask(t)} className="h-7 px-2 text-[11px]">
                              Edit
                            </GhostButton>
                            <GhostButton
                              disabled={busy === `del-task-${t.id}`}
                              onClick={() => deleteTask(t)}
                              className="h-7 px-2 text-[11px] text-rose hover:bg-rose/10"
                            >
                              Delete
                            </GhostButton>
                          </div>
                        </div>

                        {expandedTask === t.id.toString() && (
                          <div className="border-t border-line p-3 space-y-2">
                            {checklist.length === 0 ? (
                              <div className="text-[12px] text-faint">No checklist items yet.</div>
                            ) : (
                              checklist.map((item) => (
                                <div key={item.id.toString()} className="flex items-center gap-2">
                                  <input
                                    type="checkbox"
                                    checked={item.is_done}
                                    onChange={() => toggleItem(item, t.id)}
                                    className="accent-cyan"
                                  />
                                  <span className={`text-[13px] flex-1 ${item.is_done ? "line-through text-faint" : "text-dim"}`}>
                                    {item.label}
                                  </span>
                                  <button
                                    onClick={() => deleteItem(item, t.id)}
                                    className="text-faint hover:text-rose text-[11px] font-mono"
                                  >
                                    ✕
                                  </button>
                                </div>
                              ))
                            )}
                            <div className="flex gap-2 pt-1">
                              <input
                                value={newItem}
                                onChange={(e) => setNewItem(e.target.value)}
                                onKeyDown={(e) => {
                                  if (e.key === "Enter") {
                                    e.preventDefault();
                                    addItem(t.id);
                                  }
                                }}
                                placeholder="New checklist item…"
                                className={inputCls}
                              />
                              <AuroraButton disabled={busy === "add-item"} onClick={() => addItem(t.id)} className="h-9 px-3 text-xs">
                                Add
                              </AuroraButton>
                            </div>
                          </div>
                        )}
                      </div>
                    ))}
                  </div>
                )}
              </GlassCard>

              {/* Allocations */}
              <GlassCard className="p-5 space-y-4">
                <div>
                  <h3 className="font-display text-[15px] font-semibold">Allocations</h3>
                  <p className="text-[11.5px] text-faint">Allocate employees so they can log time on this project.</p>
                </div>
                {roster === null ? (
                  <div className="text-sm text-dim p-2 animate-pulse">Loading roster…</div>
                ) : (
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
                    {roster.map((m) => (
                      <label
                        key={m.employee_id.toString()}
                        className="flex items-center gap-2 p-2.5 rounded-xl border border-line bg-glass cursor-pointer hover:border-cyan/40"
                      >
                        <input
                          type="checkbox"
                          checked={m.allocated}
                          disabled={busy === `alloc-${m.employee_id}`}
                          onChange={() => toggleAllocation(m)}
                          className="accent-cyan"
                        />
                        <span className="text-[13px] text-dim flex-1">
                          {m.full_name} <span className="text-faint font-mono text-[11px]">({m.employee_code})</span>
                        </span>
                      </label>
                    ))}
                  </div>
                )}
              </GlassCard>
            </>
          )}
        </div>
      </div>

      {/* Project modal */}
      {showProjForm && (
        <div className="fixed inset-0 bg-void/70 grid place-items-center z-50 p-4 backdrop-blur-sm">
          <div className="glass rounded-3xl p-6 w-full max-w-[460px] space-y-4 border border-line">
            <h3 className="font-display text-[16px] font-semibold">{editingProj ? "Edit Project" : "Create Project"}</h3>
            <form onSubmit={submitProj} className="space-y-4">
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">PROJECT NAME</span>
                <input value={pName} onChange={(e) => setPName(e.target.value)} className={inputCls} placeholder="e.g. Apollo Rebuild" />
              </label>
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">CUSTOMER</span>
                <input value={pCustomer} onChange={(e) => setPCustomer(e.target.value)} className={inputCls} placeholder="e.g. Acme Corp" />
              </label>
              <div className="flex gap-2 justify-end pt-2">
                <GhostButton onClick={() => setShowProjForm(false)} className="h-10 px-4 text-sm">
                  Cancel
                </GhostButton>
                <AuroraButton disabled={busy === "proj-form"} className="h-10 px-5 text-sm">
                  {editingProj ? "Update" : "Create"}
                </AuroraButton>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Task modal */}
      {showTaskForm && (
        <div className="fixed inset-0 bg-void/70 grid place-items-center z-50 p-4 backdrop-blur-sm">
          <div className="glass rounded-3xl p-6 w-full max-w-[460px] space-y-4 border border-line">
            <h3 className="font-display text-[16px] font-semibold">{editingTask ? "Edit Task" : "Create Task"}</h3>
            <form onSubmit={submitTask} className="space-y-4">
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">TASK NAME</span>
                <input value={tName} onChange={(e) => setTName(e.target.value)} className={inputCls} placeholder="e.g. API integration" />
              </label>
              <div className="grid grid-cols-2 gap-3 items-end">
                <label className="flex items-center gap-2 text-[13px] text-dim">
                  <input type="checkbox" checked={tBillable} onChange={(e) => setTBillable(e.target.checked)} className="accent-cyan" />
                  Billable
                </label>
                <label className="block space-y-1.5">
                  <span className="text-[11px] font-mono tracking-wider text-faint">RATE ($/h)</span>
                  <input value={tRate} type="number" min="0" step="0.01" onChange={(e) => setTRate(e.target.value)} className={inputCls} />
                </label>
              </div>
              <div className="flex gap-2 justify-end pt-2">
                <GhostButton onClick={() => setShowTaskForm(false)} className="h-10 px-4 text-sm">
                  Cancel
                </GhostButton>
                <AuroraButton disabled={busy === "task-form"} className="h-10 px-5 text-sm">
                  {editingTask ? "Update" : "Create"}
                </AuroraButton>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
}
