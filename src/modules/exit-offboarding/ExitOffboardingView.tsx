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
import type { ExitRequestDto, ExitClearanceDto } from "../../types";

export function ExitOffboardingView() {
  const [requests, setRequests] = useState<ExitRequestDto[]>([]);
  const [selectedRequest, setSelectedRequest] = useState<ExitRequestDto | null>(null);
  const [clearances, setClearances] = useState<ExitClearanceDto[]>([]);
  const [toast, setToast] = useState<Toast>(null);
  const [loading, setLoading] = useState(false);
  const [actioning, setActioning] = useState<string | null>(null);

  // Form states (Create & Update)
  const [showEditForm, setShowEditForm] = useState(false);
  const [employeeId, setEmployeeId] = useState("");
  const [category, setCategory] = useState("Resignation");
  const [reason, setReason] = useState("");
  const [lwd, setLwd] = useState("");
  const [editStatus, setEditStatus] = useState("PendingClearance");

  const loadRequests = async () => {
    setLoading(true);
    try {
      const data = await transport.getExitRequests();
      setRequests(data);
      if (data.length > 0) {
        if (!selectedRequest || !data.some((r) => r.id === selectedRequest.id)) {
          setSelectedRequest(data[0]);
          await loadClearances(data[0].id);
        } else {
          const updated = data.find((r) => r.id === selectedRequest.id);
          if (updated) {
            setSelectedRequest(updated);
            await loadClearances(updated.id);
          }
        }
      } else {
        setSelectedRequest(null);
        setClearances([]);
      }
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setLoading(false);
    }
  };

  const loadClearances = async (requestId: bigint | string) => {
    try {
      const data = await transport.getExitClearances(requestId);
      setClearances(data);
    } catch (e) {
      setToast({ kind: "err", text: `Clearances load failed: ${(e as Error).message}` });
    }
  };

  useEffect(() => {
    loadRequests().catch(() => {});
  }, []);

  const selectRequest = async (req: ExitRequestDto) => {
    setSelectedRequest(req);
    setShowEditForm(false);
    await loadClearances(req.id);
  };

  const handleInitiate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!employeeId || !reason || !lwd) {
      setToast({ kind: "err", text: "Please fill in all offboarding fields." });
      return;
    }
    setActioning("initiate");
    setToast(null);
    try {
      const reqId = await transport.initiateExit(employeeId, category, reason, lwd);
      setToast({ kind: "ok", text: `Exit process initiated. Request ID: ${reqId}` });
      setEmployeeId("");
      setReason("");
      setLwd("");
      await loadRequests();
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setActioning(null);
    }
  };

  const handleUpdateExit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedRequest) return;
    setActioning("update-exit");
    setToast(null);
    try {
      await transport.updateExitRequest(selectedRequest.id, category, reason, lwd, editStatus);
      setToast({ kind: "ok", text: "Exit request updated successfully." });
      setShowEditForm(false);
      await loadRequests();
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setActioning(null);
    }
  };

  const handleDeleteExit = async (requestId: bigint | string) => {
    if (!confirm("ACID ROLLBACK ALERT: Deleting this exit request will abort the offboarding process, delete all department clearance tickets, and restore the employee status back to ACTIVE. Are you sure you want to proceed?")) return;
    setActioning(`delete-${requestId.toString()}`);
    setToast(null);
    try {
      await transport.deleteExitRequest(requestId);
      setToast({ kind: "ok", text: "Exit request deleted and employee status restored to Active." });
      setSelectedRequest(null);
      setClearances([]);
      await loadRequests();
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setActioning(null);
    }
  };

  const handleClear = async (dept: string) => {
    if (!selectedRequest) return;
    setActioning(`clear-${dept}`);
    setToast(null);
    try {
      await transport.updateClearanceStatus(selectedRequest.id, dept);
      setToast({ kind: "ok", text: `Successfully signed off ${dept} clearance.` });
      await loadRequests();
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setActioning(null);
    }
  };

  const openEditForm = () => {
    if (!selectedRequest) return;
    setCategory(selectedRequest.category);
    setReason(selectedRequest.reason);
    setLwd(selectedRequest.last_working_day);
    setEditStatus(selectedRequest.status);
    setShowEditForm(true);
  };

  const pendingRequestsCount = requests.filter((r) => r.status === "PendingClearance").length;
  const approvedRequestsCount = requests.filter((r) => r.status === "Approved").length;

  return (
    <div className="max-w-[1100px] space-y-6">
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile
          label="EXIT REQUESTS"
          value={String(requests.length)}
          aux={<Chip tone="dim">total files registered</Chip>}
        />
        <KpiTile
          label="PENDING CLEARANCE"
          value={String(pendingRequestsCount)}
          tone="amber"
          aux={<Chip tone="amber">active offboardings</Chip>}
        />
        <KpiTile
          label="COMPLETED ARCHIVES"
          value={String(approvedRequestsCount)}
          tone="mint"
          aux={<Chip tone="mint">terminated & revoked</Chip>}
        />
      </div>

      <ToastBox toast={toast} />

      <div className="grid lg:grid-cols-3 gap-5">
        {/* Left column: Exit Request List & Form */}
        <div className="lg:col-span-2 space-y-5">
          <GlassCard className="p-5 space-y-4">
            <div className="flex justify-between items-center">
              <div>
                <h3 className="font-display text-[15px] font-semibold text-ink">
                  Offboarding Request Registry
                </h3>
                <p className="text-[12px] text-dim">
                  All resignations and terminations currently crossing the clearance matrix.
                </p>
              </div>
              <AuroraButton onClick={loadRequests} className="h-8 px-3 text-[12px]">
                Sync Registry
              </AuroraButton>
            </div>

            {loading && requests.length === 0 ? (
              <div className="text-center py-6 text-dim text-sm animate-pulse">
                Loading files through firewall...
              </div>
            ) : requests.length === 0 ? (
              <div className="text-center py-8 text-dim text-sm border border-dashed border-line rounded-xl bg-glass">
                No active exit requests registered.
              </div>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full border-collapse text-left text-[12.5px]">
                  <thead>
                    <tr className="border-b border-line text-faint font-mono text-[10.5px] uppercase tracking-wider">
                      <th className="pb-2.5 font-semibold">Employee</th>
                      <th className="pb-2.5 font-semibold">Category</th>
                      <th className="pb-2.5 font-semibold">LWD</th>
                      <th className="pb-2.5 font-semibold">Status</th>
                      <th className="pb-2.5 font-semibold text-right">Clearance</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-line/30">
                    {requests.map((r) => (
                      <tr
                        key={r.id}
                        onClick={() => selectRequest(r)}
                        className={`cursor-pointer transition-colors hover:bg-glasshi/15 ${
                          selectedRequest?.id === r.id ? "bg-glasshi/30 font-semibold" : ""
                        }`}
                      >
                        <td className="py-3 font-mono text-ink">
                          EMP-{r.employee_id.toString()}
                        </td>
                        <td className="py-3">
                          <Chip tone={r.category === "Termination" ? "rose" : "amber"}>
                            {r.category}
                          </Chip>
                        </td>
                        <td className="py-3 font-mono text-dim">{r.last_working_day}</td>
                        <td className="py-3">
                          <Chip tone={r.status === "Approved" ? "mint" : "amber"}>{r.status}</Chip>
                        </td>
                        <td className="py-3 text-right">
                          <span className="text-[11.5px] font-mono text-cyan">
                            {selectedRequest?.id === r.id ? "Inspecting ▸" : "View Details"}
                          </span>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </GlassCard>

          {/* Edit form toggle */}
          {showEditForm && selectedRequest && (
            <GlassCard className="p-5 border border-cyan/35 bg-cyan/5">
              <h3 className="font-display text-[14px] font-semibold text-ink mb-3">
                Edit Exit request: EMP-{selectedRequest.employee_id.toString()}
              </h3>
              <form onSubmit={handleUpdateExit} className="space-y-4">
                <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                  <label className="block space-y-1.5">
                    <span className="text-[11px] font-mono tracking-wider text-faint">CATEGORY</span>
                    <select
                      className="w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                      value={category}
                      onChange={(e) => setCategory(e.target.value)}
                    >
                      <option value="Resignation">Resignation</option>
                      <option value="Termination">Termination</option>
                      <option value="Deceased">Deceased</option>
                    </select>
                  </label>
                  <label className="block space-y-1.5">
                    <span className="text-[11px] font-mono tracking-wider text-faint">STATUS</span>
                    <select
                      className="w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                      value={editStatus}
                      onChange={(e) => setEditStatus(e.target.value)}
                    >
                      <option value="Draft">Draft</option>
                      <option value="PendingClearance">PendingClearance</option>
                      <option value="Approved">Approved</option>
                      <option value="Rejected">Rejected</option>
                    </select>
                  </label>
                  <label className="block space-y-1.5">
                    <span className="text-[11px] font-mono tracking-wider text-faint">LAST WORKING DAY</span>
                    <input
                      type="date"
                      className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                      value={lwd}
                      onChange={(e) => setLwd(e.target.value)}
                      required
                    />
                  </label>
                </div>
                <label className="block space-y-1.5">
                  <span className="text-[11px] font-mono tracking-wider text-faint">REASON</span>
                  <textarea
                    className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60 min-h-[70px] resize-none"
                    value={reason}
                    onChange={(e) => setReason(e.target.value)}
                    required
                  />
                </label>
                <div className="flex justify-end gap-3">
                  <GhostButton onClick={() => setShowEditForm(false)} className="px-4 py-2">
                    Cancel
                  </GhostButton>
                  <AuroraButton
                    type="submit"
                    disabled={actioning === "update-exit"}
                    className="h-10 px-5 text-[13.5px]"
                  >
                    {actioning === "update-exit" ? "Updating..." : "Save Changes"}
                  </AuroraButton>
                </div>
              </form>
            </GlassCard>
          )}

          {/* Clearance detail checker */}
          {selectedRequest && !showEditForm && (
            <GlassCard className="p-5 space-y-4">
              <div className="flex flex-wrap justify-between items-center gap-3">
                <div>
                  <h4 className="font-display text-[14px] font-semibold text-ink">
                    Clearance Matrix for Employee:{" "}
                    <span className="font-mono text-cyan">
                      EMP-{selectedRequest.employee_id.toString()}
                    </span>
                  </h4>
                  <p className="text-[12px] text-faint">
                    Status: {selectedRequest.status} · Last Working Day:{" "}
                    <span className="font-mono text-dim">{selectedRequest.last_working_day}</span>
                  </p>
                </div>
                <div className="flex gap-2">
                  <GhostButton onClick={openEditForm} className="px-2.5 py-1 text-[11px]">
                    Edit request
                  </GhostButton>
                  <GhostButton
                    onClick={() => handleDeleteExit(selectedRequest.id)}
                    className="px-2.5 py-1 text-[11px] border-rose/30 text-rose hover:bg-rose/10"
                  >
                    Abort/Delete
                  </GhostButton>
                </div>
              </div>

              <p className="text-[12.5px] text-dim bg-glasshi/10 p-2.5 rounded-lg border border-line/45 italic">
                &ldquo;{selectedRequest.reason}&rdquo;
              </p>

              <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                {clearances.map((c) => {
                  const isCompleted = c.status === "Completed";
                  const canSign = !isCompleted && selectedRequest.status === "PendingClearance";
                  return (
                    <div
                      key={c.id}
                      className={`flex items-center justify-between p-3 rounded-xl border transition-all ${
                        isCompleted ? "border-mint/20 bg-mint/5" : "border-line bg-glass"
                      }`}
                    >
                      <div>
                        <div className="font-semibold text-[13px] text-ink">{c.department}</div>
                        <div className="text-[11px] text-faint font-mono">
                          {isCompleted
                            ? `Signed: EMP-${c.signed_off_by?.toString()} @ ${new Date(
                                c.signed_off_at || ""
                              ).toLocaleDateString()}`
                            : "Awaiting approval"}
                        </div>
                      </div>

                      <div>
                        {canSign ? (
                          <AuroraButton
                            onClick={() => handleClear(c.department)}
                            disabled={actioning !== null}
                            className="h-7 px-3 text-[11px]"
                          >
                            {actioning === `clear-${c.department}` ? "Signing..." : "Sign Off"}
                          </AuroraButton>
                        ) : (
                          <Chip tone={isCompleted ? "mint" : "dim"}>{c.status}</Chip>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            </GlassCard>
          )}
        </div>

        {/* Right column: Form to initiate offboarding */}
        <div>
          <GlassCard className="p-5 space-y-4">
            <div>
              <h3 className="font-display text-[15px] font-semibold text-ink">
                Initiate Offboarding Flow
              </h3>
              <p className="text-[12px] text-dim">
                Initiate resignation or termination. Spawns checkpoints IT, Finance, HR, and Operations.
              </p>
            </div>

            <form onSubmit={handleInitiate} className="space-y-4">
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">
                  EMPLOYEE UUID
                </span>
                <input
                  type="text"
                  placeholder="Enter employee UUID"
                  className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                  value={employeeId}
                  onChange={(e) => setEmployeeId(e.target.value)}
                  required
                />
              </label>

              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">
                  EXIT CATEGORY
                </span>
                <select
                  className="w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                  value={category}
                  onChange={(e) => setCategory(e.target.value)}
                >
                  <option value="Resignation">Resignation</option>
                  <option value="Termination">Termination</option>
                  <option value="Deceased">Deceased</option>
                </select>
              </label>

              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">
                  LAST WORKING DAY (YYYY-MM-DD)
                </span>
                <input
                  type="date"
                  className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                  value={lwd}
                  onChange={(e) => setLwd(e.target.value)}
                  required
                />
              </label>

              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">
                  REASON FOR EXIT
                </span>
                <textarea
                  placeholder="Provide brief offboarding justification..."
                  className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60 min-h-[80px] resize-none"
                  value={reason}
                  onChange={(e) => setReason(e.target.value)}
                  required
                />
              </label>

              <AuroraButton
                type="submit"
                disabled={actioning !== null}
                className="w-full h-10 text-[13.5px]"
              >
                {actioning === "initiate" ? "Processing..." : "Trigger Exit Checkpoints"}
              </AuroraButton>
            </form>
          </GlassCard>
        </div>
      </div>
    </div>
  );
}
