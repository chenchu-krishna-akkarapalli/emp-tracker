import { useEffect, useState } from "react";
import {
  AuroraButton,
  Chip,
  GlassCard,
  KpiTile,
  ToastBox,
  type Toast,
  GhostButton,
} from "../../components/ui";
import { transport } from "../../lib/transport";
import type { OnboardingTaskDto, SessionDto } from "../../types";

export function OnboardingView() {
  const [session, setSession] = useState<SessionDto | null>(null);
  const [employeeId, setEmployeeId] = useState("");
  const [tasks, setTasks] = useState<OnboardingTaskDto[]>([]);
  const [toast, setToast] = useState<Toast>(null);
  const [loading, setLoading] = useState(false);
  const [actioning, setActioning] = useState<string | null>(null);

  // Form states
  const [showForm, setShowForm] = useState(false);
  const [editingTask, setEditingTask] = useState<OnboardingTaskDto | null>(null);
  const [taskName, setTaskName] = useState("");
  const [deptMask, setDeptMask] = useState(1);
  const [taskStatus, setTaskStatus] = useState("Pending");
  const [dependencyId, setDependencyId] = useState("");
  const [documentId, setDocumentId] = useState("");

  const init = async () => {
    const sess = await transport.currentSession();
    setSession(sess);
    if (sess) {
      setEmployeeId(String(sess.employee_id));
      await loadTasks(String(sess.employee_id));
    }
  };

  const loadTasks = async (empId: string) => {
    if (!empId) return;
    setLoading(true);
    try {
      const data = await transport.getOnboardingTasks(empId);
      setTasks(data);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    init().catch(() => {});
  }, []);

  const handleFinalize = async (taskId: string) => {
    setActioning(taskId);
    setToast(null);
    try {
      await transport.finalizeOnboardingTask(taskId);
      setToast({ kind: "ok", text: "Task finalized successfully!" });
      await loadTasks(employeeId);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setActioning(null);
    }
  };

  const handleCreateOrUpdate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!taskName) {
      setToast({ kind: "err", text: "Task name is required." });
      return;
    }
    setActioning("form-submit");
    setToast(null);
    try {
      const depVal = dependencyId.trim() ? dependencyId.trim() : null;
      const docVal = documentId.trim() ? documentId.trim() : null;
      
      if (editingTask) {
        await transport.updateOnboardingTask(editingTask.id, taskName, deptMask, taskStatus, depVal, docVal);
        setToast({ kind: "ok", text: "Onboarding task updated successfully." });
      } else {
        const id = await transport.createOnboardingTask(employeeId, taskName, deptMask, taskStatus, depVal, docVal);
        setToast({ kind: "ok", text: `Onboarding task created successfully. ID: ${id}` });
      }
      resetForm();
      await loadTasks(employeeId);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setActioning(null);
    }
  };

  const handleDelete = async (taskId: string) => {
    if (!confirm("Are you sure you want to delete this task?")) return;
    setActioning(`delete-${taskId}`);
    setToast(null);
    try {
      await transport.deleteOnboardingTask(taskId);
      setToast({ kind: "ok", text: "Onboarding task deleted successfully." });
      await loadTasks(employeeId);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setActioning(null);
    }
  };

  const openCreateForm = () => {
    resetForm();
    setShowForm(true);
  };

  const openEditForm = (t: OnboardingTaskDto) => {
    setEditingTask(t);
    setTaskName(t.task_name);
    setDeptMask(t.department_mask);
    setTaskStatus(t.status);
    setDependencyId(t.dependency_id != null ? String(t.dependency_id) : "");
    setDocumentId(t.document_id != null ? String(t.document_id) : "");
    setShowForm(true);
  };

  const resetForm = () => {
    setEditingTask(null);
    setTaskName("");
    setDeptMask(1);
    setTaskStatus("Pending");
    setDependencyId("");
    setDocumentId("");
    setShowForm(false);
  };

  const getDeptName = (mask: number) => {
    switch (mask) {
      case 1:
        return "HR";
      case 2:
        return "IT";
      case 4:
        return "Operations";
      case 8:
        return "Finance";
      default:
        return "General";
    }
  };

  const completedCount = tasks.filter((t) => t.status === "Completed").length;
  const totalCount = tasks.length;
  const pctComplete = totalCount > 0 ? Math.round((completedCount / totalCount) * 100) : 0;

  return (
    <div className="max-w-[1100px] space-y-6">
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile
          label="ONBOARDING PROGRESS"
          value={`${pctComplete}%`}
          tone={pctComplete === 100 ? "mint" : "cyan"}
          aux={<Chip tone="dim">{`${completedCount} / ${totalCount} tasks completed`}</Chip>}
        />
        <KpiTile
          label="CURRENT TARGET EMPLOYEE"
          value={employeeId ? employeeId.substring(0, 8).toUpperCase() : "None"}
          aux={
            <span className="text-[12px] text-faint">
              {employeeId === String(session?.employee_id ?? "") ? "Active user profile" : "Inspected profile"}
            </span>
          }
        />
        <KpiTile
          label="COMPLIANCE CHECKS"
          value={pctComplete === 100 ? "PASSED" : "PENDING"}
          tone={pctComplete === 100 ? "mint" : "amber"}
          aux={<Chip tone={pctComplete === 100 ? "mint" : "amber"}>{pctComplete === 100 ? "active" : "pre_onboarding"}</Chip>}
        />
      </div>

      <ToastBox toast={toast} />

      {showForm && (
        <GlassCard className="p-5 border border-cyan/35 bg-cyan/5">
          <h3 className="font-display text-[15px] font-semibold text-ink mb-4">
            {editingTask ? "Edit Onboarding Task" : "Assign New Onboarding Task"}
          </h3>
          <form onSubmit={handleCreateOrUpdate} className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <label className="block space-y-1.5">
              <span className="text-[11px] font-mono tracking-wider text-faint">TASK NAME</span>
              <input
                type="text"
                placeholder="e.g. Workspace provisioning"
                className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                value={taskName}
                onChange={(e) => setTaskName(e.target.value)}
                required
              />
            </label>

            <label className="block space-y-1.5">
              <span className="text-[11px] font-mono tracking-wider text-faint">OWNER DEPARTMENT</span>
              <select
                className="w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                value={deptMask}
                onChange={(e) => setDeptMask(Number(e.target.value))}
              >
                <option value={1}>HR (Mask 1)</option>
                <option value={2}>IT (Mask 2)</option>
                <option value={4}>Operations (Mask 4)</option>
                <option value={8}>Finance (Mask 8)</option>
              </select>
            </label>

            <label className="block space-y-1.5">
              <span className="text-[11px] font-mono tracking-wider text-faint">INITIAL STATUS</span>
              <select
                className="w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                value={taskStatus}
                onChange={(e) => setTaskStatus(e.target.value)}
              >
                <option value="Pending">Pending</option>
                <option value="Blocked">Blocked</option>
                <option value="Completed">Completed</option>
              </select>
            </label>

            <label className="block space-y-1.5">
              <span className="text-[11px] font-mono tracking-wider text-faint">DEPENDENCY TASK UUID (Optional)</span>
              <select
                className="w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                value={dependencyId}
                onChange={(e) => setDependencyId(e.target.value)}
              >
                <option value="">No dependency</option>
                {tasks.filter(t => !editingTask || t.id !== editingTask.id).map(t => (
                  <option key={String(t.id)} value={String(t.id)}>{t.task_name} ({String(t.id).substring(0, 8)})</option>
                ))}
              </select>
            </label>

            <label className="block space-y-1.5 md:col-span-2">
              <span className="text-[11px] font-mono tracking-wider text-faint">LINKED SECURE DOCUMENT UUID (Optional)</span>
              <input
                type="text"
                placeholder="Enter document UUID if contract signing is required"
                className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                value={documentId}
                onChange={(e) => setDocumentId(e.target.value)}
              />
            </label>

            <div className="md:col-span-2 flex justify-end gap-3 pt-2">
              <GhostButton onClick={resetForm} className="px-4 py-2">
                Cancel
              </GhostButton>
              <AuroraButton
                type="submit"
                disabled={actioning === "form-submit"}
                className="h-10 px-5 text-[13.5px]"
              >
                {actioning === "form-submit" ? "Saving..." : "Save Task"}
              </AuroraButton>
            </div>
          </form>
        </GlassCard>
      )}

      <GlassCard className="p-6 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <h2 className="font-display text-[16px] font-semibold text-ink">
              Cross-Department Onboarding Checklist
            </h2>
            <p className="text-[12.5px] text-dim">
              Bitwise task ownership and dependency cascades. When all mandatory tasks are completed, the profile automatically activates.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-3">
            <input
              type="text"
              placeholder="Search Employee UUID"
              className="rounded-xl border border-line bg-glass px-3.5 py-1.5 text-[13px] text-ink placeholder:text-faint outline-none focus:border-cyan/60"
              value={employeeId}
              onChange={(e) => setEmployeeId(e.target.value)}
            />
            <AuroraButton onClick={() => loadTasks(employeeId)} disabled={loading} className="h-9 px-4 text-[13px]">
              Query
            </AuroraButton>
            <GhostButton onClick={openCreateForm} className="px-4 py-2">
              Add Task
            </GhostButton>
          </div>
        </div>

        {loading && tasks.length === 0 ? (
          <div className="text-center py-8 text-dim text-sm animate-pulse">
            Retrieving checklist records from the secure vault...
          </div>
        ) : tasks.length === 0 ? (
          <div className="text-center py-8 text-dim text-sm border border-dashed border-line rounded-xl bg-glass">
            Enter an employee UUID above or add a task to display their onboarding checklist.
          </div>
        ) : (
          <div className="space-y-3">
            {tasks.map((task) => {
              const isBlocked = task.status === "Blocked";
              const isCompleted = task.status === "Completed";
              const isPending = task.status === "Pending";

              return (
                <div
                  key={task.id}
                  className={`flex items-center justify-between p-4 rounded-xl border transition-all ${
                    isCompleted
                      ? "border-mint/25 bg-mint/5"
                      : isBlocked
                      ? "border-line/40 bg-glass opacity-70"
                      : "border-cyan/25 bg-cyan/5"
                  }`}
                >
                  <div className="flex items-start gap-3.5">
                    <div className="mt-1">
                      {isCompleted ? (
                        <div className="w-5 h-5 rounded-full bg-mint text-void flex items-center justify-center text-[11px] font-bold">✓</div>
                      ) : isBlocked ? (
                        <div className="w-5 h-5 rounded-full bg-glasshi border border-line text-faint flex items-center justify-center text-[10px] font-bold">🔒</div>
                      ) : (
                        <div className="w-5 h-5 rounded-full border border-cyan flex items-center justify-center text-[11px] font-bold text-cyan">•</div>
                      )}
                    </div>
                    <div>
                      <div className={`font-semibold text-[13.5px] ${isCompleted ? "line-through text-dim" : "text-ink"}`}>
                        {task.task_name}
                      </div>
                      <div className="flex flex-wrap gap-2 mt-1">
                        <Chip tone={isCompleted ? "mint" : isBlocked ? "dim" : "cyan"}>
                          Owner: {getDeptName(task.department_mask)}
                        </Chip>
                        {task.dependency_id && (
                          <Chip tone="dim">
                            Depends on: {String(task.dependency_id).substring(0, 8).toUpperCase()}
                          </Chip>
                        )}
                        {task.document_id && (
                          <Chip tone="violet">
                            Linked Doc: {String(task.document_id).substring(0, 8).toUpperCase()}
                          </Chip>
                        )}
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center gap-2">
                    {isPending ? (
                      <AuroraButton
                        onClick={() => handleFinalize(String(task.id))}
                        disabled={actioning !== null}
                        className="h-8 px-3 text-[12px]"
                      >
                        {actioning === String(task.id) ? "Processing..." : "Complete"}
                      </AuroraButton>
                    ) : (
                      <span
                        className={`text-[12px] font-semibold font-mono uppercase tracking-wider ${
                          isCompleted ? "text-mint" : "text-faint"
                        }`}
                      >
                        {task.status}
                      </span>
                    )}
                    <GhostButton
                      onClick={() => openEditForm(task)}
                      disabled={actioning !== null}
                      className="px-2 py-1 text-[11.5px]"
                    >
                      Edit
                    </GhostButton>
                    <GhostButton
                      onClick={() => handleDelete(String(task.id))}
                      disabled={actioning !== null}
                      className="px-2 py-1 text-[11.5px] border-rose/30 text-rose hover:bg-rose/10"
                    >
                      Delete
                    </GhostButton>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </GlassCard>
    </div>
  );
}
