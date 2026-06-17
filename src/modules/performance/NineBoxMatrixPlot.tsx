import { useState, useEffect } from "react";
import { GlassCard, KpiTile, AuroraButton, ToastBox, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { KraRecordDto, PeerFeedbackDto, EmployeeRoleDto, SessionDto } from "../../types";

type EmployeePlot = {
  id: string;
  code: string;
  name: string;
  performance: "Low" | "Medium" | "High";
  potential: "Low" | "Medium" | "High";
  rating: number;
};

export function NineBoxMatrixPlot() {
  const [activeTab, setActiveTab] = useState<"matrix" | "kras" | "feedback">("matrix");
  const [employees, setEmployees] = useState<EmployeePlot[]>([]);
  const [kras, setKras] = useState<KraRecordDto[]>([]);
  const [feedback, setFeedback] = useState<PeerFeedbackDto[]>([]);
  const [session, setSession] = useState<SessionDto | null>(null);

  // Form states - KRA Score
  const [selectedKraId, setSelectedKraId] = useState("");
  const [newScore, setNewScore] = useState("");

  // Form states - Peer Feedback
  const [selectedEmployeeId, setSelectedEmployeeId] = useState("");
  const [newFeedbackText, setNewFeedbackText] = useState("");
  const [newFeedbackRating, setNewFeedbackRating] = useState("");
  const [toast, setToast] = useState<Toast>(null);

  // Cohort state
  const [cohortError, setCohortError] = useState<string | null>(null);
  const [rawEmployees, setRawEmployees] = useState<EmployeeRoleDto[]>([]);

  const loadData = async () => {
    try {
      const s = await transport.currentSession();
      setSession(s);

      const emps = await transport.getEmployeesWithRoles();
      setRawEmployees(emps);
      
      if (emps.length > 0) {
        setSelectedEmployeeId(emps[0].employee_id.toString());
      }

      // Map to EmployeePlot with some deterministic mock ratings for potential
      const mapped: EmployeePlot[] = emps.map((e) => {
        const idNum = Number(e.employee_id);
        const performance: "Low" | "Medium" | "High" = idNum % 3 === 0 ? "High" : idNum % 3 === 1 ? "Medium" : "Low";
        const potential: "Low" | "Medium" | "High" = idNum % 2 === 0 ? "High" : "Medium";
        return {
          id: e.employee_id.toString(),
          code: e.employee_code,
          name: e.full_name,
          performance,
          potential,
          rating: idNum % 2 === 0 ? 4.5 : 3.8
        };
      });
      setEmployees(mapped);

      if (s) {
        const k = await transport.getKraRecords(Number(s.employee_id));
        setKras(k);
        if (k.length > 0) {
          setSelectedKraId(k[0].id.toString());
        }
      }

      // Load cohort feedback
      try {
        const fb = await transport.getAnonymousFeedbackCohort();
        setFeedback(fb);
        setCohortError(null);
      } catch (err: any) {
        // This fails if cohort is < 5 responses (anonymity boundary floor lock)
        setCohortError(err.message || "Anonymity floor boundary lock.");
        setFeedback([]);
      }
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load performance data." });
    }
  };

  useEffect(() => {
    loadData();
  }, []);

  const handleUpdateKra = async (e: React.FormEvent) => {
    e.preventDefault();
    const scoreVal = parseFloat(newScore);
    if (isNaN(scoreVal) || scoreVal < 0 || scoreVal > 5) {
      setToast({ kind: "err", text: "Score must be a number between 0 and 5.0." });
      return;
    }
    try {
      await transport.submitKraGrades(Number(selectedKraId), scoreVal);
      setNewScore("");
      setToast({ kind: "ok", text: "KRA grade updated and saved to audit ledger." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to update KRA." });
    }
  };

  const handleAddFeedback = async (e: React.FormEvent) => {
    e.preventDefault();
    const ratingVal = parseFloat(newFeedbackRating);
    if (!newFeedbackText || isNaN(ratingVal) || ratingVal < 0 || ratingVal > 5 || !selectedEmployeeId) {
      setToast({ kind: "err", text: "Please supply feedback text, target employee, and rating between 0 and 5.0." });
      return;
    }

    try {
      // Scramble logic to protect identity before sending (or backend does it too)
      const scrambled = newFeedbackText.replace(/\b(I|me|my|we|our)\b/gi, "[scrubbed]");
      
      // Submit feedback for active cycle (mock cycle_id = 1)
      await transport.submitPeerFeedback(Number(selectedEmployeeId), 1, scrambled, ratingVal);
      
      setNewFeedbackText("");
      setNewFeedbackRating("");
      setToast({ kind: "ok", text: "Feedback committed successfully to the anonymous ledger." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to submit feedback." });
    }
  };

  // 9-Box Placement helper
  const getEmployeesInBox = (perf: "Low" | "Medium" | "High", pot: "Low" | "Medium" | "High") => {
    return employees.filter(e => e.performance === perf && e.potential === pot);
  };

  const weightedKraScore = kras.length
    ? (kras.reduce((sum, k) => sum + ((k.score || 0) * (k.weight / 100)), 0)).toFixed(2)
    : "0.00";
  const avgRating = employees.length
    ? (employees.reduce((sum, e) => sum + e.rating, 0) / employees.length).toFixed(2)
    : "0.00";

  const anonymityTone = cohortError ? "amber" : "mint";
  const anonymityLabel = cohortError ? "COHORT LOCK ACTIVE" : "SECURE COHORT UNLOCKED";

  const canGrade = session?.permissions.includes("performance:UPDATE");
  const canFeedback = session?.permissions.includes("performance:CREATE");

  return (
    <div className="max-w-[1100px] space-y-6">
      <div className="flex items-center justify-between border-b border-line pb-4">
        <div>
          <h1 className="font-display text-xl font-bold text-ink">Growth Appraisals & Nine-Box Matrix</h1>
          <p className="text-xs text-dim mt-1">Grade operational KRAs, map potential matrices, and submit anonymized feedback.</p>
        </div>
        <div className="flex bg-glass rounded-xl p-1 border border-line">
          <button
            onClick={() => setActiveTab("matrix")}
            className={`px-4 py-1.5 text-xs font-semibold rounded-lg transition-all ${
              activeTab === "matrix" ? "bg-cyan/15 text-cyan" : "text-faint hover:text-ink"
            }`}
          >
            9-Box Matrix
          </button>
          <button
            onClick={() => setActiveTab("kras")}
            className={`px-4 py-1.5 text-xs font-semibold rounded-lg transition-all ${
              activeTab === "kras" ? "bg-cyan/15 text-cyan" : "text-faint hover:text-ink"
            }`}
          >
            KRA Metrics
          </button>
          <button
            onClick={() => setActiveTab("feedback")}
            className={`px-4 py-1.5 text-xs font-semibold rounded-lg transition-all ${
              activeTab === "feedback" ? "bg-cyan/15 text-cyan" : "text-faint hover:text-ink"
            }`}
          >
            Anonymous 360 Feedback
          </button>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="WEIGHTED KRA SCORE" value={`${weightedKraScore} / 5.00`} tone="cyan" />
        <KpiTile label="AVERAGE APPRAISAL RATING" value={`${avgRating} / 5.00`} tone="mint" />
        <KpiTile
          label="ANONYMITY SECURITY LEVEL"
          value={cohortError ? "Locked" : `${feedback.length} Submissions`}
          tone={anonymityTone}
          aux={
            <span className={`text-[10px] font-bold ${cohortError ? "text-amber" : "text-mint"}`}>
              {anonymityLabel}
            </span>
          }
        />
      </div>

      <ToastBox toast={toast} />

      {activeTab === "matrix" ? (
        <GlassCard className="p-6 space-y-4">
          <h2 className="text-sm font-bold tracking-wider text-faint uppercase">9-Box Performance-Potential Grid</h2>
          <div className="grid grid-cols-4 gap-2 border border-line/50 p-2 rounded-2xl bg-sheet">
            {/* Axis headers */}
            <div className="flex items-center justify-center font-mono text-[10px] text-faint border-r border-line">
              POTENTIAL ↓ / PERF →
            </div>
            <div className="text-center font-mono text-[10px] text-faint py-1">LOW</div>
            <div className="text-center font-mono text-[10px] text-faint py-1">MEDIUM</div>
            <div className="text-center font-mono text-[10px] text-faint py-1">HIGH</div>

            {/* High Potential Row */}
            <div className="flex items-center justify-center font-mono text-[10px] text-faint border-r border-line py-6">
              HIGH
            </div>
            {(["Low", "Medium", "High"] as const).map((perf) => (
              <div key={perf} className="border border-line/40 rounded-xl p-3 bg-glass/20 min-h-[90px] space-y-2">
                {getEmployeesInBox(perf, "High").map((e) => (
                  <div key={e.id} className="text-[11px] font-medium text-dim bg-glasshi/30 px-2 py-1 rounded-lg">
                    {e.name}
                  </div>
                ))}
              </div>
            ))}

            {/* Medium Potential Row */}
            <div className="flex items-center justify-center font-mono text-[10px] text-faint border-r border-line py-6">
              MEDIUM
            </div>
            {(["Low", "Medium", "High"] as const).map((perf) => (
              <div key={perf} className="border border-line/40 rounded-xl p-3 bg-glass/20 min-h-[90px] space-y-2">
                {getEmployeesInBox(perf, "Medium").map((e) => (
                  <div key={e.id} className="text-[11px] font-medium text-dim bg-glasshi/30 px-2 py-1 rounded-lg">
                    {e.name}
                  </div>
                ))}
              </div>
            ))}

            {/* Low Potential Row */}
            <div className="flex items-center justify-center font-mono text-[10px] text-faint border-r border-line py-6">
              LOW
            </div>
            {(["Low", "Medium", "High"] as const).map((perf) => (
              <div key={perf} className="border border-line/40 rounded-xl p-3 bg-glass/20 min-h-[90px] space-y-2">
                {getEmployeesInBox(perf, "Low").map((e) => (
                  <div key={e.id} className="text-[11px] font-medium text-dim bg-glasshi/30 px-2 py-1 rounded-lg">
                    {e.name}
                  </div>
                ))}
              </div>
            ))}
          </div>
        </GlassCard>
      ) : activeTab === "kras" ? (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
          <GlassCard className="p-5 lg:col-span-2 space-y-4">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Operational KRA Scorecard</h2>
            <div className="overflow-x-auto">
              <table className="w-full text-left border-collapse text-xs">
                <thead>
                  <tr className="border-b border-line text-faint">
                    <th className="py-2.5">Key Result Area Title</th>
                    <th className="py-2.5">Weight</th>
                    <th className="py-2.5">Score Assigned</th>
                  </tr>
                </thead>
                <tbody>
                  {kras.map((k) => (
                    <tr key={k.id.toString()} className="border-b border-line/35 text-dim hover:text-ink">
                      <td className="py-3 font-semibold">{k.title}</td>
                      <td className="py-3 font-mono">{k.weight}%</td>
                      <td className="py-3 font-mono text-cyan">{k.score !== null ? `${k.score} / 5.0` : "Not Graded"}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </GlassCard>

          <GlassCard className="p-5 space-y-4">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Grade KRA Target</h2>
            {canGrade ? (
              <form onSubmit={handleUpdateKra} className="space-y-3.5">
                <div>
                  <label className="block text-[11px] font-mono text-faint mb-1.5">SELECT KRA</label>
                  <select
                    value={selectedKraId}
                    onChange={(e) => setSelectedKraId(e.target.value)}
                    className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                  >
                    {kras.map((k) => (
                      <option key={k.id.toString()} value={k.id.toString()} className="bg-sheet">
                        {k.title}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-[11px] font-mono text-faint mb-1.5">GRADE SCORE (0.0 to 5.0)</label>
                  <input
                    type="number"
                    step="0.1"
                    placeholder="e.g. 4.5"
                    value={newScore}
                    onChange={(e) => setNewScore(e.target.value)}
                    className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                  />
                </div>
                <AuroraButton type="submit" className="w-full py-2.5 text-xs">
                  Commit Grade to Ledger
                </AuroraButton>
              </form>
            ) : (
              <div className="text-xs text-faint py-8 text-center flex flex-col items-center justify-center gap-2">
                <span>🔒 Action Locked</span>
                <span className="text-[10px]">Requires performance:UPDATE clearance.</span>
              </div>
            )}
          </GlassCard>
        </div>
      ) : (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
          <GlassCard className="p-5 lg:col-span-2 space-y-4">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Anonymized Cohort Feedback Logs</h2>
            {cohortError ? (
              <div className="p-8 border border-line/45 bg-glass/20 rounded-2xl flex flex-col items-center justify-center text-center gap-2">
                <span className="text-xl">🔒</span>
                <h3 className="font-semibold text-xs text-ink">Anonymity Cohort Limit Enforced</h3>
                <p className="text-[11px] text-faint max-w-sm">
                  {cohortError}. At least 5 distinct responses must be submitted before summary statistics or feedback threads can be verified in public view.
                </p>
              </div>
            ) : (
              <div className="space-y-3">
                {feedback.map((fb) => (
                  <div key={fb.id.toString()} className="border border-line/40 p-3 rounded-xl bg-glass/10 space-y-1.5">
                    <p className="text-[11px] text-dim font-medium italic" data-pii>
                      "{fb.feedback_scrambled}"
                    </p>
                    <div className="flex justify-between items-center text-[10px] text-faint">
                      <span>Rating: {fb.rating} / 5.0</span>
                      <span>{fb.created_at.split("T")[0]}</span>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </GlassCard>

          <GlassCard className="p-5 space-y-4">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Submit Peer Feedback</h2>
            {canFeedback ? (
              <form onSubmit={handleAddFeedback} className="space-y-3.5">
                <div>
                  <label className="block text-[11px] font-mono text-faint mb-1.5">TARGET EMPLOYEE</label>
                  <select
                    value={selectedEmployeeId}
                    onChange={(e) => setSelectedEmployeeId(e.target.value)}
                    className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                  >
                    {rawEmployees.map((e) => (
                      <option key={e.employee_id.toString()} value={e.employee_id.toString()} className="bg-sheet">
                        {e.full_name} ({e.employee_code})
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-[11px] font-mono text-faint mb-1.5">FEEDBACK DESCRIPTION</label>
                  <textarea
                    placeholder="Provide professional notes..."
                    value={newFeedbackText}
                    onChange={(e) => setNewFeedbackText(e.target.value)}
                    rows={4}
                    className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60 resize-none"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-mono text-faint mb-1.5">RATING (0.0 to 5.0)</label>
                  <input
                    type="number"
                    step="0.1"
                    placeholder="e.g. 4.5"
                    value={newFeedbackRating}
                    onChange={(e) => setNewFeedbackRating(e.target.value)}
                    className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                  />
                </div>
                <AuroraButton type="submit" className="w-full py-2.5 text-xs">
                  Scrub and Commit Feedback
                </AuroraButton>
              </form>
            ) : (
              <div className="text-xs text-faint py-8 text-center flex flex-col items-center justify-center gap-2">
                <span>🔒 Action Locked</span>
                <span className="text-[10px]">Requires performance:CREATE clearance.</span>
              </div>
            )}
          </GlassCard>
        </div>
      )}
    </div>
  );
}
