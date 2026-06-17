/**
 * Module `rbac` — Roles & Permissions management UI (PLAYBOOK_RBAC_SECURITY Task 4).
 * Two tabs: Role Management (permission matrix grid) and Employee Assignment.
 * Frontend is cosmetic only — the Rust core re-validates every call.
 */
import { useCallback, useEffect, useState } from "react";
import {
  AuroraButton,
  Chip,
  GhostButton,
  GlassCard,
  type Toast,
  ToastBox,
} from "../../components/ui";
import { transport } from "../../lib/transport";
import type {
  AssignRoleReq,
  CreateRoleReq,
  EmployeeRoleDto,
  RoleDto,
  UpdateRoleReq,
} from "../../types";

type Tab = "roles" | "assign";

const PERMISSION_SPACES = [
  {
    key: "clearance_mask" as const,
    label: "ESS",
    bits: [
      { mask: 0b0001, label: "Read Profile" },
      { mask: 0b0010, label: "Write Personal" },
      { mask: 0b0100, label: "Write Financial" },
      { mask: 0b1000, label: "Manager Review" },
    ],
  },
  {
    key: "attendance_mask" as const,
    label: "Attendance",
    bits: [
      { mask: 0b0001, label: "Can Punch" },
      { mask: 0b0010, label: "Bypass Geofence" },
      { mask: 0b0100, label: "Adjust Timelogs" },
      { mask: 0b1000, label: "Override Shifts" },
    ],
  },
  {
    key: "leave_clearance_mask" as const,
    label: "Leave",
    bits: [
      { mask: 0b0001, label: "View Balances" },
      { mask: 0b0010, label: "Submit Request" },
      { mask: 0b0100, label: "Execute Approvals" },
      { mask: 0b1000, label: "Admin Override" },
    ],
  },
  {
    key: "shift_clearance_mask" as const,
    label: "Shifts",
    bits: [
      { mask: 0b0001, label: "View Roster" },
      { mask: 0b0010, label: "Modify Schedule" },
      { mask: 0b0100, label: "Override Conflict" },
      { mask: 0b1000, label: "Define Patterns" },
    ],
  },
  {
    key: "timesheet_clearance_mask" as const,
    label: "Timesheets",
    bits: [
      { mask: 0b0001, label: "Log Hours" },
      { mask: 0b0010, label: "Manage Projects" },
      { mask: 0b0100, label: "Approve Timesheet" },
      { mask: 0b1000, label: "Export Financials" },
    ],
  },
  {
    key: "payroll_clearance_mask" as const,
    label: "Payroll",
    bits: [
      { mask: 0b0001, label: "View Payslips" },
      { mask: 0b0010, label: "Declare Tax" },
      { mask: 0b0100, label: "Execute Pay Run" },
      { mask: 0b1000, label: "Revize Config" },
    ],
  },
] as const;

type MaskKey = (typeof PERMISSION_SPACES)[number]["key"];
type MaskState = Record<MaskKey, number>;

const EMPTY_MASKS: MaskState = {
  clearance_mask: 0,
  attendance_mask: 0,
  leave_clearance_mask: 0,
  shift_clearance_mask: 0,
  timesheet_clearance_mask: 0,
  payroll_clearance_mask: 0,
};

function masksFromRole(r: RoleDto | null): MaskState {
  if (!r) return { ...EMPTY_MASKS };
  return {
    clearance_mask: r.clearance_mask,
    attendance_mask: r.attendance_mask,
    leave_clearance_mask: r.leave_clearance_mask,
    shift_clearance_mask: r.shift_clearance_mask,
    timesheet_clearance_mask: r.timesheet_clearance_mask,
    payroll_clearance_mask: r.payroll_clearance_mask,
  };
}

function totalBits(masks: MaskState): number {
  return Object.values(masks).reduce((sum, m) => {
    let count = 0;
    for (let i = 0; i < 4; i++) if (m & (1 << i)) count++;
    return sum + count;
  }, 0);
}

// ── Permission Matrix ────────────────────────────────────────────────────────

function PermissionMatrix({
  masks,
  onChange,
  readOnly,
}: {
  masks: MaskState;
  onChange: (next: MaskState) => void;
  readOnly?: boolean;
}) {
  const toggle = (key: MaskKey, bit: number) => {
    if (readOnly) return;
    onChange({ ...masks, [key]: masks[key] ^ bit });
  };

  const toggleAll = (key: MaskKey) => {
    if (readOnly) return;
    const allOn = masks[key] === 0b1111;
    onChange({ ...masks, [key]: allOn ? 0 : 0b1111 });
  };

  return (
    <div className="space-y-1">
      {PERMISSION_SPACES.map((space) => (
        <div key={space.key} className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => toggleAll(space.key)}
            disabled={readOnly}
            className="w-[100px] shrink-0 text-left text-[11px] font-mono tracking-wider text-faint
                       hover:text-ink transition disabled:hover:text-faint"
          >
            {space.label}
          </button>
          <div className="flex gap-1.5 flex-wrap">
            {space.bits.map((b) => {
              const on = (masks[space.key] & b.mask) !== 0;
              return (
                <button
                  key={b.mask}
                  type="button"
                  onClick={() => toggle(space.key, b.mask)}
                  disabled={readOnly}
                  className={`px-2.5 py-1 rounded-lg text-[11px] font-mono transition border ${
                    on
                      ? "border-cyan/40 bg-cyan/15 text-cyan"
                      : "border-line bg-glass text-faint"
                  } ${readOnly ? "" : "hover:border-cyan/60 cursor-pointer"}`}
                >
                  {b.label}
                </button>
              );
            })}
          </div>
        </div>
      ))}
    </div>
  );
}

// ── Role Editor Panel ────────────────────────────────────────────────────────

function RoleEditor({
  role,
  onSave,
  onCancel,
  saving,
}: {
  role: RoleDto | null;
  onSave: (data: CreateRoleReq | UpdateRoleReq) => void;
  onCancel: () => void;
  saving: boolean;
}) {
  const isEdit = role !== null;
  const [name, setName] = useState(role?.name ?? "");
  const [description, setDescription] = useState(role?.description ?? "");
  const [masks, setMasks] = useState<MaskState>(masksFromRole(role));

  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    if (isEdit) {
      const req: UpdateRoleReq = {
        role_id: role.id,
        name: role.is_system ? null : name,
        description: role.is_system ? null : description,
        ...masks,
      };
      onSave(req);
    } else {
      onSave({ name, description, ...masks });
    }
  };

  return (
    <GlassCard className="p-5 space-y-4">
      <div className="flex items-center justify-between">
        <div className="font-display text-[15px] font-semibold">
          {isEdit ? `Edit: ${role.name}` : "Create Role"}
        </div>
        <GhostButton onClick={onCancel} className="px-3 py-1.5">Cancel</GhostButton>
      </div>

      <form onSubmit={submit} className="space-y-4">
        {!(isEdit && role.is_system) && (
          <div className="grid grid-cols-2 gap-3">
            <label className="block space-y-1">
              <span className="text-[10px] font-mono tracking-wider text-faint">NAME</span>
              <input
                value={name}
                onChange={(e) => setName(e.currentTarget.value)}
                required
                maxLength={50}
                className="w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13px]
                           font-mono text-ink placeholder:text-faint outline-none transition focus:border-cyan/60"
                placeholder="e.g. Manager"
              />
            </label>
            <label className="block space-y-1">
              <span className="text-[10px] font-mono tracking-wider text-faint">DESCRIPTION</span>
              <input
                value={description}
                onChange={(e) => setDescription(e.currentTarget.value)}
                className="w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13px]
                           font-mono text-ink placeholder:text-faint outline-none transition focus:border-cyan/60"
                placeholder="Role description"
              />
            </label>
          </div>
        )}

        <div>
          <div className="text-[10px] font-mono tracking-wider text-faint mb-2">PERMISSION MATRIX</div>
          <PermissionMatrix masks={masks} onChange={setMasks} />
        </div>

        <div className="flex items-center gap-3 pt-2">
          <AuroraButton type="submit" disabled={saving || (!name.trim() && !isEdit)} className="px-5 py-2">
            {saving ? "Saving…" : isEdit ? "Update Role" : "Create Role"}
          </AuroraButton>
          <span className="text-[11px] font-mono text-faint">
            {totalBits(masks)}/24 permissions granted
          </span>
        </div>
      </form>
    </GlassCard>
  );
}

// ── Roles Tab ────────────────────────────────────────────────────────────────

function RolesTab() {
  const [roles, setRoles] = useState<RoleDto[]>([]);
  const [editing, setEditing] = useState<RoleDto | null | "new">(null);
  const [toast, setToast] = useState<Toast>(null);
  const [saving, setSaving] = useState(false);

  const load = useCallback(async () => {
    try {
      setRoles(await transport.listRoles());
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    }
  }, []);

  useEffect(() => { void load(); }, [load]);

  const handleSave = async (data: CreateRoleReq | UpdateRoleReq) => {
    setSaving(true);
    try {
      if ("role_id" in data) {
        await transport.updateRole(data);
        setToast({ kind: "ok", text: "Role updated. Permissions cascaded to all assigned employees." });
      } else {
        await transport.createRole(data);
        setToast({ kind: "ok", text: "Role created." });
      }
      setEditing(null);
      await load();
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (r: RoleDto) => {
    if (r.is_system) return;
    try {
      await transport.deleteRole(String(r.id));
      setToast({ kind: "ok", text: `Role "${r.name}" deleted.` });
      await load();
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    }
  };

  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between">
        <div>
          <div className="font-display text-[15px] font-semibold">Roles</div>
          <div className="text-[11px] text-faint">{roles.length} role{roles.length !== 1 ? "s" : ""} configured</div>
        </div>
        {editing === null && (
          <AuroraButton onClick={() => setEditing("new")} className="px-4 py-2">+ New Role</AuroraButton>
        )}
      </div>

      <ToastBox toast={toast} />

      {editing !== null && (
        <RoleEditor
          role={editing === "new" ? null : editing}
          onSave={handleSave}
          onCancel={() => setEditing(null)}
          saving={saving}
        />
      )}

      <div className="space-y-3">
        {roles.map((r) => (
          <GlassCard key={r.id} className="p-4 space-y-3">
            <div className="flex items-center gap-2">
              <span className="font-display text-[14px] font-semibold">{r.name}</span>
              {r.is_system && <Chip tone="violet">system</Chip>}
              <Chip tone="cyan">{totalBits(masksFromRole(r))}/24</Chip>
              <div className="ml-auto flex gap-2">
                <GhostButton onClick={() => setEditing(r)} className="px-3 py-1">
                  Edit
                </GhostButton>
                {!r.is_system && (
                  <button
                    onClick={() => { void handleDelete(r); }}
                    className="text-[12px] text-faint hover:text-rose transition px-2 py-1 rounded-lg hover:bg-glasshi"
                  >
                    Delete
                  </button>
                )}
              </div>
            </div>
            {r.description && (
              <div className="text-[12px] text-dim">{r.description}</div>
            )}
            <PermissionMatrix masks={masksFromRole(r)} onChange={() => {}} readOnly />
          </GlassCard>
        ))}
      </div>
    </div>
  );
}

// ── Assignment Tab ───────────────────────────────────────────────────────────

function AssignTab() {
  const [employees, setEmployees] = useState<EmployeeRoleDto[]>([]);
  const [roles, setRoles] = useState<RoleDto[]>([]);
  const [toast, setToast] = useState<Toast>(null);

  const load = useCallback(async () => {
    try {
      const [emps, rls] = await Promise.all([
        transport.getEmployeesWithRoles(),
        transport.listRoles(),
      ]);
      setEmployees(emps);
      setRoles(rls);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    }
  }, []);

  useEffect(() => { void load(); }, [load]);

  const handleAssign = async (req: AssignRoleReq) => {
    try {
      await transport.assignRole(req);
      setToast({ kind: "ok", text: "Role assigned. Permissions updated." });
      await load();
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    }
  };

  const handleUnassign = async (employeeId: string) => {
    try {
      await transport.unassignRole(employeeId);
      setToast({ kind: "ok", text: "Role removed. Permissions cleared." });
      await load();
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    }
  };

  return (
    <div className="space-y-4">
      <div>
        <div className="font-display text-[15px] font-semibold">Employee Role Assignment</div>
        <div className="text-[11px] text-faint">
          Assigning a role cascades its permission masks to the employee.
        </div>
      </div>

      <ToastBox toast={toast} />

      <GlassCard className="overflow-x-auto">
        <table className="w-full text-[13px]">
          <thead>
            <tr className="border-b border-line text-left text-[10px] font-mono tracking-wider text-faint">
              <th className="px-4 py-3">CODE</th>
              <th className="px-4 py-3">NAME</th>
              <th className="px-4 py-3">CURRENT ROLE</th>
              <th className="px-4 py-3">PERMISSIONS</th>
              <th className="px-4 py-3">ACTIONS</th>
            </tr>
          </thead>
          <tbody>
            {employees.map((emp) => (
              <tr key={emp.employee_id} className="border-b border-line/50 hover:bg-glasshi transition">
                <td className="px-4 py-3 font-mono text-cyan">{emp.employee_code}</td>
                <td className="px-4 py-3">{emp.full_name}</td>
                <td className="px-4 py-3">
                  {emp.role_name ? (
                    <Chip tone="violet">{emp.role_name}</Chip>
                  ) : (
                    <span className="text-faint text-[11px]">none</span>
                  )}
                </td>
                <td className="px-4 py-3">
                  <span className="font-mono text-[11px] text-dim">
                    {totalBits({
                      clearance_mask: emp.clearance_mask,
                      attendance_mask: emp.attendance_mask,
                      leave_clearance_mask: emp.leave_clearance_mask,
                      shift_clearance_mask: emp.shift_clearance_mask,
                      timesheet_clearance_mask: emp.timesheet_clearance_mask,
                      payroll_clearance_mask: emp.payroll_clearance_mask,
                    })}/24
                  </span>
                </td>
                <td className="px-4 py-3">
                  <div className="flex items-center gap-2">
                    <select
                      value={emp.role_id != null ? String(emp.role_id) : ""}
                      onChange={(e) => {
                        const val = e.currentTarget.value;
                        if (val) {
                          void handleAssign({ employee_id: emp.employee_id, role_id: BigInt(val) });
                        }
                      }}
                      className="rounded-lg border border-line bg-glass px-2 py-1 text-[12px]
                                 font-mono text-ink outline-none cursor-pointer"
                    >
                      <option value="">— assign —</option>
                      {roles.map((r) => (
                        <option key={String(r.id)} value={String(r.id)}>{r.name}</option>
                      ))}
                    </select>
                    {emp.role_id && (
                      <button
                        onClick={() => { void handleUnassign(String(emp.employee_id)); }}
                        className="text-[11px] text-faint hover:text-rose transition px-2 py-0.5 rounded"
                      >
                        remove
                      </button>
                    )}
                  </div>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </GlassCard>
    </div>
  );
}

// ── Main View ────────────────────────────────────────────────────────────────

export function RbacView() {
  const [tab, setTab] = useState<Tab>("roles");

  return (
    <div className="max-w-[960px] space-y-5">
      <GlassCard className="p-5 space-y-3">
        <div className="flex items-center gap-3">
          <div className="font-display text-[17px] font-semibold">RBAC Security</div>
          <Chip tone="cyan">bitmask RBAC</Chip>
          <Chip tone="mint">zero-trust</Chip>
        </div>
        <p className="text-[13px] text-dim leading-relaxed">
          Manage named roles with granular permission matrices across 6 clearance spaces (24 bits).
          Assigning a role cascades its masks to the employee record — the Rust core re-validates on every IPC call.
        </p>
      </GlassCard>

      <div className="flex gap-2">
        {(["roles", "assign"] as Tab[]).map((t) => (
          <button
            key={t}
            onClick={() => setTab(t)}
            className={`px-4 py-2 rounded-xl text-[13px] font-semibold transition border ${
              tab === t
                ? "border-cyan/35 text-ink bg-gradient-to-br from-cyan/15 to-violet/15"
                : "border-line text-faint hover:bg-glasshi hover:text-ink"
            }`}
          >
            {t === "roles" ? "Role Management" : "Employee Assignment"}
          </button>
        ))}
      </div>

      {tab === "roles" ? <RolesTab /> : <AssignTab />}
    </div>
  );
}
