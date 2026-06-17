import { useState, useEffect } from "react";
import { GlassCard, Chip, KpiTile, ToastBox, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { SalaryRevisionDto, HikeGateDto, SessionDto } from "../../types";

export function HikeSanctionGate() {
  const [gates, setGates] = useState<HikeGateDto[]>([]);
  const [revisions, setRevisions] = useState<SalaryRevisionDto[]>([]);
  const [session, setSession] = useState<SessionDto | null>(null);
  const [toast, setToast] = useState<Toast>(null);

  const loadData = async () => {
    try {
      const s = await transport.currentSession();
      setSession(s);
      
      const gt = await transport.getPendingSanctions();
      setGates(gt);

      const revs = await transport.getSalaryRevisions();
      setRevisions(revs);
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load hike gates." });
    }
  };

  useEffect(() => {
    loadData();
  }, []);

  const handleSanction = async (revisionId: number, approved: boolean) => {
    try {
      await transport.sanctionPerformanceHike(revisionId, approved, "signed-sig-hash-placeholder");
      setToast({ kind: "ok", text: `Revision ${approved ? "approved" : "rejected"} successfully.` });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to sanction revision." });
    }
  };

  const getRevisionDetails = (revisionId: bigint) => {
    return revisions.find(r => r.id === revisionId);
  };

  const canSanction = session?.permissions.includes("compensation:APPROVE");

  return (
    <div className="max-w-[1100px] space-y-6">
      <div>
        <h1 className="font-display text-xl font-bold text-ink">Hike Sanction Gates</h1>
        <p className="text-xs text-dim mt-1">Multi-manager authorization flow for proposed compensation revisions.</p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="PENDING GATES" value={`${gates.length} active`} tone="violet" />
        <KpiTile label="TOTAL REVISIONS UNDER REVIEW" value={`${revisions.filter(r => r.status === "Pending").length}`} tone="cyan" />
      </div>

      <ToastBox toast={toast} />

      <GlassCard className="p-5 space-y-4">
        <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Active Hike Sanctions</h2>
        {gates.length === 0 ? (
          <p className="text-xs text-faint">No pending sanctions in the gate pipeline.</p>
        ) : (
          <div className="space-y-4">
            {gates.map((g) => {
              const rev = getRevisionDetails(g.revision_id);
              return (
                <div key={g.id.toString()} className="border border-line bg-glass/20 p-4 rounded-xl space-y-3">
                  <div className="flex justify-between items-start">
                    <div>
                      <h3 className="font-semibold text-xs text-ink">Gate Level {g.rank_level}: Manager {g.manager_name}</h3>
                      <p className="text-[11px] text-dim mt-0.5">Revision ID: {g.revision_id.toString()}</p>
                    </div>
                    <div>
                      <Chip tone="amber">Pending Approval</Chip>
                    </div>
                  </div>

                  {rev && (
                    <div className="bg-glass/10 p-3 rounded-lg border border-line/35 grid grid-cols-1 md:grid-cols-3 gap-3 text-xs">
                      <div>
                        <span className="block text-[10px] text-faint uppercase">Employee</span>
                        <span className="font-semibold">{rev.employee_name} ({rev.employee_code})</span>
                      </div>
                      <div>
                        <span className="block text-[10px] text-faint uppercase">Proposed CTC</span>
                        <span className="font-mono text-cyan" data-pii>₹{rev.new_annual_ctc.toLocaleString()}</span>
                      </div>
                      <div>
                        <span className="block text-[10px] text-faint uppercase">Justification</span>
                        <span className="text-dim italic">"{rev.justification}"</span>
                      </div>
                    </div>
                  )}

                  <div className="flex items-center gap-2 pt-1">
                    {canSanction ? (
                      <>
                        <button
                          onClick={() => handleSanction(Number(g.revision_id), true)}
                          className="px-3 py-1.5 text-xs font-semibold bg-mint/15 text-mint rounded-lg hover:bg-mint/25 transition-all"
                        >
                          Approve Revision
                        </button>
                        <button
                          onClick={() => handleSanction(Number(g.revision_id), false)}
                          className="px-3 py-1.5 text-xs font-semibold bg-rose/15 text-rose rounded-lg hover:bg-rose/25 transition-all"
                        >
                          Reject Revision
                        </button>
                      </>
                    ) : (
                      <span className="text-[11px] text-faint flex items-center gap-1.5">
                        🔒 Actions Locked (Requires compensation:APPROVE permission)
                      </span>
                    )}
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
