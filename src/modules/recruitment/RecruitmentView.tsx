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
import type { CandidateDto } from "../../types";

export function RecruitmentView() {
  const [candidates, setCandidates] = useState<CandidateDto[]>([]);
  const [toast, setToast] = useState<Toast>(null);
  const [loading, setLoading] = useState(false);
  const [actioning, setActioning] = useState<string | null>(null);

  // Form states (Create & Update)
  const [showForm, setShowForm] = useState(false);
  const [editingCandidate, setEditingCandidate] = useState<CandidateDto | null>(null);
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [stage, setStage] = useState("PreOnboarding");
  const [equipment, setEquipment] = useState("");

  const loadCandidates = async () => {
    setLoading(true);
    try {
      const data = await transport.getCandidates();
      setCandidates(data);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadCandidates().catch(() => {});
  }, []);

  const handleConvert = async (candidateId: bigint) => {
    setActioning(candidateId.toString());
    setToast(null);
    try {
      const empId = await transport.convertCandidateToEmployee(candidateId);
      setToast({
        kind: "ok",
        text: `Successfully converted candidate to Employee record: ${empId}`,
      });
      await loadCandidates();
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setActioning(null);
    }
  };

  const handleCreateOrUpdate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name || !email) {
      setToast({ kind: "err", text: "Please enter name and email." });
      return;
    }
    setActioning("form-submit");
    setToast(null);
    try {
      if (editingCandidate) {
        await transport.updateCandidate(editingCandidate.id, name, email, stage, equipment);
        setToast({ kind: "ok", text: "Candidate updated successfully." });
      } else {
        const id = await transport.createCandidate(name, email, stage, equipment);
        setToast({ kind: "ok", text: `Candidate created successfully. ID: ${id}` });
      }
      resetForm();
      await loadCandidates();
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setActioning(null);
    }
  };

  const handleDelete = async (candidateId: bigint) => {
    if (!confirm("Are you sure you want to delete this candidate?")) return;
    setActioning(`delete-${candidateId}`);
    setToast(null);
    try {
      await transport.deleteCandidate(candidateId);
      setToast({ kind: "ok", text: "Candidate deleted successfully." });
      await loadCandidates();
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

  const openEditForm = (c: CandidateDto) => {
    setEditingCandidate(c);
    setName(c.name);
    setEmail(c.email);
    setStage(c.onboarding_stage);
    setEquipment(c.mapped_equipment);
    setShowForm(true);
  };

  const resetForm = () => {
    setEditingCandidate(null);
    setName("");
    setEmail("");
    setStage("PreOnboarding");
    setEquipment("");
    setShowForm(false);
  };

  const preOnboardingCount = candidates.filter((c) => c.onboarding_stage === "PreOnboarding").length;
  const convertedCount = candidates.filter((c) => c.onboarding_stage === "Converted").length;

  return (
    <div className="max-w-[1100px] space-y-6">
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile
          label="TOTAL CANDIDATES"
          value={String(candidates.length)}
          aux={<Chip tone="dim">in recruitment pool</Chip>}
        />
        <KpiTile
          label="PRE-ONBOARDING"
          value={String(preOnboardingCount)}
          tone="amber"
          aux={<Chip tone="amber">ready to convert</Chip>}
        />
        <KpiTile
          label="CONVERTED TO EMPLOYEES"
          value={String(convertedCount)}
          tone="mint"
          aux={<Chip tone="mint">onboarding initiated</Chip>}
        />
      </div>

      <ToastBox toast={toast} />

      {showForm && (
        <GlassCard className="p-5 border border-cyan/35 bg-cyan/5">
          <h3 className="font-display text-[15px] font-semibold text-ink mb-4">
            {editingCandidate ? "Edit Candidate Profile" : "Register New Candidate"}
          </h3>
          <form onSubmit={handleCreateOrUpdate} className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <label className="block space-y-1.5">
              <span className="text-[11px] font-mono tracking-wider text-faint">CANDIDATE NAME</span>
              <input
                type="text"
                placeholder="Enter full name"
                className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                value={name}
                onChange={(e) => setName(e.target.value)}
                required
              />
            </label>

            <label className="block space-y-1.5">
              <span className="text-[11px] font-mono tracking-wider text-faint">EMAIL ADDRESS</span>
              <input
                type="email"
                placeholder="candidate@email.com"
                className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                required
              />
            </label>

            <label className="block space-y-1.5">
              <span className="text-[11px] font-mono tracking-wider text-faint">ONBOARDING STAGE</span>
              <select
                className="w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                value={stage}
                onChange={(e) => setStage(e.target.value)}
              >
                <option value="Sourced">Sourced</option>
                <option value="PreOnboarding">PreOnboarding</option>
                <option value="Converted">Converted</option>
              </select>
            </label>

            <label className="block space-y-1.5">
              <span className="text-[11px] font-mono tracking-wider text-faint">MAPPED ASSETS</span>
              <input
                type="text"
                placeholder="e.g. MacBook Pro, Monitor"
                className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                value={equipment}
                onChange={(e) => setEquipment(e.target.value)}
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
                {actioning === "form-submit" ? "Saving..." : "Save Candidate"}
              </AuroraButton>
            </div>
          </form>
        </GlassCard>
      )}

      <GlassCard className="p-6 space-y-4">
        <div className="flex flex-wrap justify-between items-center gap-3">
          <div>
            <h2 className="font-display text-[16px] font-semibold text-ink">
              Sandboxed Candidate Pipeline
            </h2>
            <p className="text-[12.5px] text-dim">
              Untrusted candidate profiles waiting for zero-trust conversion gates into Core HR.
            </p>
          </div>
          <div className="flex gap-2">
            <GhostButton onClick={openCreateForm} className="px-4 py-2">
              Add Candidate
            </GhostButton>
            <AuroraButton onClick={loadCandidates} disabled={loading} className="h-9 px-4 text-[13px]">
              {loading ? "Refreshing..." : "Sync Pipeline"}
            </AuroraButton>
          </div>
        </div>

        {loading && candidates.length === 0 ? (
          <div className="text-center py-8 text-dim text-sm animate-pulse">
            Loading candidate pipeline through the firewall...
          </div>
        ) : candidates.length === 0 ? (
          <div className="text-center py-8 text-dim text-sm border border-dashed border-line rounded-xl bg-glass">
            No candidates in the recruitment pipeline.
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full border-collapse text-left text-[13px]">
              <thead>
                <tr className="border-b border-line text-faint font-mono text-[11px] uppercase tracking-wider">
                  <th className="pb-3 pt-1 font-semibold">Name</th>
                  <th className="pb-3 pt-1 font-semibold">Email</th>
                  <th className="pb-3 pt-1 font-semibold">Allotted Asset</th>
                  <th className="pb-3 pt-1 font-semibold">Pipeline Stage</th>
                  <th className="pb-3 pt-1 font-semibold">Created</th>
                  <th className="pb-3 pt-1 font-semibold text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-line/40">
                {candidates.map((c) => (
                  <tr key={c.id.toString()} className="hover:bg-glasshi/20 transition-colors">
                    <td className="py-3.5 font-semibold text-ink">{c.name}</td>
                    <td className="py-3.5 text-dim font-mono">{c.email}</td>
                    <td className="py-3.5 text-dim">{c.mapped_equipment || "None"}</td>
                    <td className="py-3.5">
                      <Chip
                        tone={
                          c.onboarding_stage === "Converted"
                            ? "mint"
                            : c.onboarding_stage === "PreOnboarding"
                            ? "amber"
                            : "cyan"
                        }
                      >
                        {c.onboarding_stage}
                      </Chip>
                    </td>
                    <td className="py-3.5 text-faint font-mono">
                      {new Date(c.created_at).toLocaleDateString()}
                    </td>
                    <td className="py-3.5 text-right space-x-2">
                      <GhostButton
                        onClick={() => openEditForm(c)}
                        disabled={actioning !== null}
                        className="px-2 py-1 text-[11.5px]"
                      >
                        Edit
                      </GhostButton>
                      <GhostButton
                        onClick={() => handleDelete(c.id)}
                        disabled={actioning !== null}
                        className="px-2 py-1 text-[11.5px] border-rose/30 text-rose hover:bg-rose/10"
                      >
                        Delete
                      </GhostButton>
                      {c.onboarding_stage === "PreOnboarding" ? (
                        <AuroraButton
                          onClick={() => handleConvert(c.id)}
                          disabled={actioning !== null}
                          className="h-8 px-3 text-[12px] inline-flex items-center"
                        >
                          {actioning === c.id.toString() ? "Promoting..." : "Convert"}
                        </AuroraButton>
                      ) : c.onboarding_stage === "Converted" ? (
                        <span className="text-[12px] text-mint font-semibold inline-block min-w-[60px] text-center">Converted</span>
                      ) : (
                        <span className="text-[12px] text-faint inline-block min-w-[60px] text-center">—</span>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </GlassCard>
    </div>
  );
}
