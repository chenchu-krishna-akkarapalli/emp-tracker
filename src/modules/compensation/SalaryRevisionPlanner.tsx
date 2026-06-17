import { useState, useEffect } from "react";
import { GlassCard, Chip, KpiTile, AuroraButton, ToastBox, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { SalaryRevisionDto, HikeGateDto, SessionDto } from "../../types";

export function SalaryRevisionPlanner() {
  const [activeTab, setActiveTab] = useState<"planner" | "gates">("planner");
  const [revisions, setRevisions] = useState<SalaryRevisionDto[]>([]);
  const [gates, setGates] = useState<HikeGateDto[]>([]);
  const [session, setSession] = useState<SessionDto | null>(null);
  const [empCode, setEmpCode] = useState("");
  const [proposedCtc, setProposedCtc] = useState("");
  const [justification, setJustification] = useState("");
  const [toast, setToast] = useState<Toast>(null);

  const loadData = async () => {
    try {
      const s = await transport.currentSession();
      setSession(s);
      
      const revs = await transport.getSalaryRevisions();
      setRevisions(revs);

      const gt = await transport.getPendingSanctions();
      setGates(gt);
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load compensation data." });
    }
  };

  useEffect(() => {
    loadData();
  }, []);

  const handlePropose = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!empCode || !proposedCtc || !justification) {
      setToast({ kind: "err", text: "Please populate all fields." });
      return;
    }
    const ctc = parseFloat(proposedCtc);
    if (isNaN(ctc) || ctc <= 0) {
      setToast({ kind: "err", text: "Proposed CTC must be a positive number." });
      return;
    }

    try {
      await transport.proposeSalaryRevision(empCode.toUpperCase(), ctc, justification);
      setEmpCode("");
      setProposedCtc("");
      setJustification("");
      setToast({ kind: "ok", text: "Salary revision proposed successfully and logged to audit ledger." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to propose revision." });
    }
  };

  const handleSanction = async (revisionId: number, approved: boolean) => {
    try {
      await transport.sanctionPerformanceHike(revisionId, approved, "signed-sig-hash-placeholder");
      setToast({ kind: "ok", text: `Revision ${approved ? "approved" : "rejected"} successfully.` });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to sanction revision." });
    }
  };

  const handleExecuteRelease = async () => {
    try {
      await transport.executeRevisionReleases();
      setToast({ kind: "ok", text: "Pending salary revisions executed and released successfully." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to execute revision release." });
    }
  };

  const totalPool = revisions.reduce((sum, r) => sum + r.new_annual_ctc, 0);
  const avgHike = "15.0"; // fallback or calculated if old CTC was available

  const canPropose = session?.permissions.includes("compensation:CREATE");
  const canSanction = session?.permissions.includes("compensation:APPROVE") || session?.permissions.includes("compensation:UPDATE");
  const canExecute = session?.permissions.includes("compensation:EXECUTE");

  return (
    <div className="max-w-[1100px] space-y-6">
      <div className="flex items-center justify-between border-b border-line pb-4">
        <div>
          <h1 className="font-display text-xl font-bold text-ink">Salary Revision & Compensation Planner</h1>
          <p className="text-xs text-dim mt-1">Manage corporate CTC bands, hikes, and multi-manager sanction gates.</p>
        </div>
        <div className="flex bg-glass rounded-xl p-1 border border-line">
          <button
            onClick={() => setActiveTab("planner")}
            className={`px-4 py-1.5 text-xs font-semibold rounded-lg transition-all ${
              activeTab === "planner" ? "bg-cyan/15 text-cyan" : "text-faint hover:text-ink"
            }`}
          >
            Revision Planner
          </button>
          <button
            onClick={() => setActiveTab("gates")}
            className={`px-4 py-1.5 text-xs font-semibold rounded-lg transition-all ${
              activeTab === "gates" ? "bg-cyan/15 text-cyan" : "text-faint hover:text-ink"
            }`}
          >
            Hike Sanction Gates
          </button>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="TOTAL COMPENSATION POOL" value={`₹${totalPool.toLocaleString()}`} tone="cyan" pii={true} />
        <KpiTile label="AVERAGE PROPOSED HIKE" value={`${avgHike}%`} tone="mint" />
        <KpiTile label="PENDING GATES" value={`${gates.length} active`} tone="violet" />
      </div>

      <ToastBox toast={toast} />

      {activeTab === "planner" ? (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
          <GlassCard className="p-5 lg:col-span-2 space-y-4">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Active Revision Proposals</h2>
            <div className="overflow-x-auto">
              <table className="w-full text-left border-collapse text-xs">
                <thead>
                  <tr className="border-b border-line text-faint">
                    <th className="py-2.5">Code</th>
                    <th className="py-2.5">Name</th>
                    <th className="py-2.5">Proposed CTC</th>
                    <th className="py-2.5">Status</th>
                  </tr>
                </thead>
                <tbody>
                  {revisions.map((rev) => {
                    return (
                      <tr key={rev.id.toString()} className="border-b border-line/35 text-dim hover:text-ink">
                        <td className="py-3 font-mono">{rev.employee_code}</td>
                        <td className="py-3 font-semibold">{rev.employee_name}</td>
                        <td className="py-3 font-mono text-cyan" data-pii>₹{rev.new_annual_ctc.toLocaleString()}</td>
                        <td className="py-3">
                          <Chip tone={rev.status === "Sanctioned" || rev.status === "Released" ? "mint" : rev.status === "Pending" ? "amber" : "dim"}>
                            {rev.status}
                          </Chip>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          </GlassCard>

          <GlassCard className="p-5 space-y-4">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Propose New Revision</h2>
            {canPropose ? (
              <form onSubmit={handlePropose} className="space-y-3.5">
                <div>
                  <label className="block text-[11px] font-mono text-faint mb-1.5">EMPLOYEE CODE</label>
                  <input
                    type="text"
                    placeholder="e.g. EMP-2000"
                    value={empCode}
                    onChange={(e) => setEmpCode(e.target.value)}
                    className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-mono text-faint mb-1.5">PROPOSED CTC (ANNUAL)</label>
                  <input
                    type="number"
                    placeholder="e.g. 750000"
                    value={proposedCtc}
                    onChange={(e) => setProposedCtc(e.target.value)}
                    className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-mono text-faint mb-1.5">JUSTIFICATION</label>
                  <textarea
                    placeholder="Enter business case..."
                    value={justification}
                    onChange={(e) => setJustification(e.target.value)}
                    rows={3}
                    className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60 resize-none"
                  />
                </div>
                <AuroraButton type="submit" className="w-full py-2.5 text-xs">
                  Commit Proposal to Ledger
                </AuroraButton>
              </form>
            ) : (
              <div className="text-xs text-faint py-8 text-center flex flex-col items-center justify-center gap-2">
                <span>🔒 Action Locked</span>
                <span className="text-[10px]">Requires compensation:CREATE clearance.</span>
              </div>
            )}
          </GlassCard>
        </div>
      ) : (
        <GlassCard className="p-5 space-y-4">
          <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Hike Sanction Gates Flow</h2>
          <div className="space-y-4 max-w-[600px]">
            {gates.length === 0 ? (
              <p className="text-xs text-faint">No pending sanctions in the gate pipeline.</p>
            ) : (
              gates.map((g) => (
                <div key={g.id.toString()} className="flex items-center justify-between border border-line bg-glass/20 p-4 rounded-xl">
                  <div>
                    <h3 className="font-semibold text-xs text-ink">Gate Level {g.rank_level}: Manager {g.manager_name}</h3>
                    <p className="text-[11px] text-dim mt-0.5">Revision ID: {g.revision_id.toString()}</p>
                  </div>
                  <div className="flex items-center gap-2">
                    {canSanction ? (
                      <>
                        <button
                          onClick={() => handleSanction(Number(g.revision_id), true)}
                          className="px-2.5 py-1 text-[11px] font-semibold bg-mint/15 text-mint rounded-lg hover:bg-mint/25 transition-all"
                        >
                          Approve
                        </button>
                        <button
                          onClick={() => handleSanction(Number(g.revision_id), false)}
                          className="px-2.5 py-1 text-[11px] font-semibold bg-rose/15 text-rose rounded-lg hover:bg-rose/25 transition-all"
                        >
                          Reject
                        </button>
                      </>
                    ) : (
                      <Chip tone="amber">PENDING SANCTION (🔒)</Chip>
                    )}
                  </div>
                </div>
              ))
            )}

            <div className="pt-2 flex justify-end">
              {canExecute ? (
                <AuroraButton onClick={handleExecuteRelease} className="py-2 px-4 text-[11px]">
                  Execute Revision Release
                </AuroraButton>
              ) : (
                <button
                  className="px-3 py-1.5 rounded-xl border border-line text-dim opacity-45 cursor-not-allowed text-[11px] font-semibold flex items-center gap-1.5 hover:bg-glasshi"
                  title="Requires compensation:EXECUTE"
                  disabled
                >
                  🔒 Execute Revision Release (Requires compensation:EXECUTE)
                </button>
              )}
            </div>
          </div>
        </GlassCard>
      )}
    </div>
  );
}
