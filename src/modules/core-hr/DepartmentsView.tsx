import { useEffect, useMemo, useState } from "react";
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
import type { BranchDto, DepartmentDto, EmployeeRoleDto } from "../../types";

/**
 * Department Management — CRUD over the org→branch→department tree.
 * Admin-only (ESSAccess::MANAGER_REVIEW). Every mutation crosses the AEGIS
 * gates into the Rust core and is ACID-committed to the G7 audit ledger.
 */
export function DepartmentsView() {
  const [departments, setDepartments] = useState<DepartmentDto[]>([]);
  const [branches, setBranches] = useState<BranchDto[]>([]);
  const [employees, setEmployees] = useState<EmployeeRoleDto[]>([]);
  const [toast, setToast] = useState<Toast>(null);
  const [loading, setLoading] = useState(false);
  const [actioning, setActioning] = useState<string | null>(null);

  // Form state (create + edit share one modal)
  const [showForm, setShowForm] = useState(false);
  const [editing, setEditing] = useState<DepartmentDto | null>(null);
  const [name, setName] = useState("");
  const [branchId, setBranchId] = useState("");
  const [parentId, setParentId] = useState("");
  const [headId, setHeadId] = useState("");
  const [budget, setBudget] = useState("0");

  const load = async () => {
    setLoading(true);
    try {
      const [depts, brs, emps] = await Promise.all([
        transport.getDepartments(),
        transport.getBranches(),
        transport.getEmployeesWithRoles(),
      ]);
      setDepartments(depts);
      setBranches(brs);
      setEmployees(emps);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load().catch(() => {});
  }, []);

  const totalBudget = useMemo(
    () => departments.reduce((sum, d) => sum + d.budget_limit, 0),
    [departments],
  );
  const totalMembers = useMemo(
    () => departments.reduce((sum, d) => sum + Number(d.member_count), 0),
    [departments],
  );

  const resetForm = () => {
    setEditing(null);
    setName("");
    setBranchId(branches[0] ? branches[0].id.toString() : "");
    setParentId("");
    setHeadId("");
    setBudget("0");
    setShowForm(false);
  };

  const openCreate = () => {
    resetForm();
    setBranchId(branches[0] ? branches[0].id.toString() : "");
    setShowForm(true);
  };

  const openEdit = (d: DepartmentDto) => {
    setEditing(d);
    setName(d.name);
    setBranchId(d.branch_id.toString());
    setParentId(d.parent_id ? d.parent_id.toString() : "");
    setHeadId(d.department_head_id ? d.department_head_id.toString() : "");
    setBudget(String(d.budget_limit));
    setShowForm(true);
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim() || !branchId) {
      setToast({ kind: "err", text: "Department name and branch are required." });
      return;
    }
    const budgetNum = Number(budget);
    if (Number.isNaN(budgetNum) || budgetNum < 0) {
      setToast({ kind: "err", text: "Budget must be a non-negative number." });
      return;
    }
    setActioning("form-submit");
    setToast(null);
    try {
      if (editing) {
        await transport.updateDepartment(
          editing.id,
          name.trim(),
          branchId,
          parentId || null,
          headId || null,
          budgetNum,
        );
        setToast({ kind: "ok", text: "Department updated." });
      } else {
        const id = await transport.createDepartment(
          name.trim(),
          branchId,
          parentId || null,
          headId || null,
          budgetNum,
        );
        setToast({ kind: "ok", text: `Department created. ID: ${id}` });
      }
      resetForm();
      await load();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    } finally {
      setActioning(null);
    }
  };

  const handleDelete = async (d: DepartmentDto) => {
    if (!confirm(`Delete department "${d.name}"? This cannot be undone.`)) return;
    setActioning(`delete-${d.id}`);
    setToast(null);
    try {
      await transport.deleteDepartment(d.id);
      setToast({ kind: "ok", text: "Department deleted." });
      await load();
    } catch (err) {
      setToast({ kind: "err", text: (err as Error).message });
    } finally {
      setActioning(null);
    }
  };

  const inputCls =
    "w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/50";

  return (
    <div className="max-w-[1100px] space-y-6">
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="DEPARTMENTS" value={String(departments.length)} aux={<Chip tone="cyan">Org Tree</Chip>} />
        <KpiTile label="ASSIGNED MEMBERS" value={String(totalMembers)} aux={<Chip tone="mint">Active</Chip>} />
        <KpiTile
          label="TOTAL BUDGET"
          value={`$${totalBudget.toLocaleString(undefined, { maximumFractionDigits: 0 })}`}
          aux={<Chip tone="violet">Allocated</Chip>}
        />
      </div>

      <ToastBox toast={toast} />

      <GlassCard className="p-5 space-y-4">
        <div className="flex items-center justify-between">
          <div>
            <h3 className="font-display text-[16px] font-semibold">Department Registry</h3>
            <p className="text-[11.5px] text-faint">
              Org → Branch → Department tree · ACID-secured · append-only audit.
            </p>
          </div>
          <AuroraButton onClick={openCreate} className="h-9 px-4 text-xs">
            Add Department
          </AuroraButton>
        </div>

        {loading ? (
          <div className="text-sm text-dim p-4 animate-pulse">Loading departments from the core…</div>
        ) : departments.length === 0 ? (
          <div className="text-sm text-dim p-4">No departments defined yet.</div>
        ) : (
          <div className="space-y-3">
            {departments.map((d) => (
              <div
                key={d.id.toString()}
                className="flex flex-col md:flex-row md:items-center justify-between p-4 rounded-xl border border-line bg-glass transition hover:border-cyan/40"
              >
                <div className="space-y-1">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="font-display text-[14px] font-semibold">{d.name}</span>
                    <Chip tone="cyan">{d.branch_name}</Chip>
                    {d.parent_name && <Chip tone="dim">↳ {d.parent_name}</Chip>}
                  </div>
                  <div className="text-[12px] text-dim">
                    Head: {d.head_name ?? "— unassigned —"} · Members: {Number(d.member_count)} · Budget: $
                    {d.budget_limit.toLocaleString(undefined, { maximumFractionDigits: 0 })}
                  </div>
                </div>
                <div className="flex items-center gap-2 mt-3 md:mt-0">
                  <GhostButton onClick={() => openEdit(d)} className="h-8 px-3 text-xs">
                    Edit
                  </GhostButton>
                  <GhostButton
                    disabled={actioning === `delete-${d.id}`}
                    onClick={() => handleDelete(d)}
                    className="h-8 px-2 text-xs text-rose hover:bg-rose/10"
                  >
                    Delete
                  </GhostButton>
                </div>
              </div>
            ))}
          </div>
        )}
      </GlassCard>

      {showForm && (
        <div className="fixed inset-0 bg-void/70 grid place-items-center z-50 p-4 backdrop-blur-sm">
          <div className="glass rounded-3xl p-6 w-full max-w-[520px] space-y-4 border border-line">
            <h3 className="font-display text-[16px] font-semibold">
              {editing ? "Edit Department" : "Create Department"}
            </h3>
            <form onSubmit={handleSubmit} className="space-y-4">
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">NAME</span>
                <input value={name} onChange={(e) => setName(e.target.value)} className={inputCls} placeholder="e.g. Platform Engineering" />
              </label>

              <div className="grid grid-cols-2 gap-3">
                <label className="block space-y-1.5">
                  <span className="text-[11px] font-mono tracking-wider text-faint">BRANCH</span>
                  <select value={branchId} onChange={(e) => setBranchId(e.target.value)} className={inputCls}>
                    <option value="">— select —</option>
                    {branches.map((b) => (
                      <option key={b.id.toString()} value={b.id.toString()}>
                        {b.name}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="block space-y-1.5">
                  <span className="text-[11px] font-mono tracking-wider text-faint">PARENT DEPARTMENT</span>
                  <select value={parentId} onChange={(e) => setParentId(e.target.value)} className={inputCls}>
                    <option value="">— none (top-level) —</option>
                    {departments
                      .filter((d) => !editing || d.id.toString() !== editing.id.toString())
                      .map((d) => (
                        <option key={d.id.toString()} value={d.id.toString()}>
                          {d.name}
                        </option>
                      ))}
                  </select>
                </label>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <label className="block space-y-1.5">
                  <span className="text-[11px] font-mono tracking-wider text-faint">DEPARTMENT HEAD</span>
                  <select value={headId} onChange={(e) => setHeadId(e.target.value)} className={inputCls}>
                    <option value="">— unassigned —</option>
                    {employees.map((emp) => (
                      <option key={emp.employee_id.toString()} value={emp.employee_id.toString()}>
                        {emp.full_name} ({emp.employee_code})
                      </option>
                    ))}
                  </select>
                </label>
                <label className="block space-y-1.5">
                  <span className="text-[11px] font-mono tracking-wider text-faint">BUDGET LIMIT</span>
                  <input
                    value={budget}
                    type="number"
                    min="0"
                    step="0.01"
                    onChange={(e) => setBudget(e.target.value)}
                    className={inputCls}
                  />
                </label>
              </div>

              <div className="flex gap-2 justify-end pt-2">
                <GhostButton onClick={resetForm} className="h-10 px-4 text-sm">
                  Cancel
                </GhostButton>
                <AuroraButton disabled={actioning === "form-submit"} className="h-10 px-5 text-sm">
                  {editing ? "Update" : "Create"}
                </AuroraButton>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
}
