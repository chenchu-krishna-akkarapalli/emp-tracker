import { useState, useEffect } from "react";
import { GlassCard, Chip, KpiTile, AuroraButton, ToastBox, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { PeerFeedbackDto, EmployeeRoleDto, SessionDto } from "../../types";

export function Anonymous360Feedback() {
  const [feedbackList, setFeedbackList] = useState<PeerFeedbackDto[]>([]);
  const [people, setPeople] = useState<EmployeeRoleDto[]>([]);
  const [session, setSession] = useState<SessionDto | null>(null);
  const [targetEmployeeId, setTargetEmployeeId] = useState("");
  const [rating, setRating] = useState("5");
  const [feedbackText, setFeedbackText] = useState("");
  const [toast, setToast] = useState<Toast>(null);

  const loadData = async () => {
    try {
      const s = await transport.currentSession();
      setSession(s);

      const data = await transport.getAnonymousFeedbackCohort();
      setFeedbackList(data);

      const pList = await transport.getEmployeesWithRoles();
      setPeople(pList);
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load feedback logs." });
    }
  };

  useEffect(() => {
    loadData();
  }, []);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!targetEmployeeId || !feedbackText) {
      setToast({ kind: "err", text: "Please select an employee and write feedback." });
      return;
    }

    try {
      // cycle_id = 1 (speculative default)
      await transport.submitPeerFeedback(Number(targetEmployeeId), 1, feedbackText, parseFloat(rating));
      setTargetEmployeeId("");
      setFeedbackText("");
      setToast({ kind: "ok", text: "Anonymous feedback submitted successfully." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to submit feedback." });
    }
  };

  const isCohortValid = feedbackList.length >= 5;
  const canSubmit = session?.permissions.includes("performance:CREATE") || session?.permissions.includes("performance:UPDATE");

  return (
    <div className="max-w-[1100px] space-y-6">
      <div>
        <h1 className="font-display text-xl font-bold text-ink">Anonymous 360° Feedback</h1>
        <p className="text-xs text-dim mt-1">Submit appraisals anonymously. Reports are locked behind a minimum cohort of 5 to protect anonymity.</p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="COHORT SUBMISSIONS" value={`${feedbackList.length}`} tone="violet" />
        <KpiTile label="ANONYMITY STATUS" value={isCohortValid ? "UNLOCKED (≥ 5)" : "LOCKED (< 5)"} tone={isCohortValid ? "mint" : "rose"} />
        <KpiTile label="PEER EVALUATORS" value={`${people.length}`} tone="cyan" />
      </div>

      <ToastBox toast={toast} />

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        <GlassCard className="p-5 lg:col-span-2 space-y-4">
          <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Cohort Feedback Reports</h2>
          {feedbackList.length === 0 ? (
            <p className="text-xs text-faint">No submissions recorded in the active appraisal cycle.</p>
          ) : !isCohortValid ? (
            <div className="border border-line/50 rounded-xl bg-glass/20 p-6 text-center space-y-2">
              <div className="text-xl">🔒 Cohort Locked</div>
              <p className="text-xs text-dim max-w-[400px] mx-auto">
                Feedback reports are hidden to preserve evaluator privacy. At least 5 distinct submissions are required to unlock.
              </p>
              <div className="text-[11px] font-mono text-cyan">
                Current Count: {feedbackList.length} / 5
              </div>
            </div>
          ) : (
            <div className="space-y-3">
              {feedbackList.map((f) => (
                <div key={f.id.toString()} className="border border-line bg-glass/10 p-4 rounded-xl space-y-2">
                  <div className="flex justify-between items-center text-xs">
                    <span className="font-mono text-dim">Submission #{f.id.toString()}</span>
                    <Chip tone="violet">Rating: {f.rating}/5</Chip>
                  </div>
                  <p className="text-xs text-ink leading-relaxed" data-pii>
                    {f.feedback_scrambled}
                  </p>
                </div>
              ))}
            </div>
          )}
        </GlassCard>

        <GlassCard className="p-5 space-y-4 h-fit">
          <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Submit Peer Feedback</h2>
          {canSubmit ? (
            <form onSubmit={handleSubmit} className="space-y-4">
              <div>
                <label className="block text-[11px] font-mono text-faint mb-1.5">SELECT PEER</label>
                <select
                  value={targetEmployeeId}
                  onChange={(e) => setTargetEmployeeId(e.target.value)}
                  className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                >
                  <option value="">-- Choose Peer --</option>
                  {people
                    .filter(p => p.employee_id !== session?.employee_id)
                    .map(p => (
                      <option key={p.employee_id.toString()} value={p.employee_id.toString()}>
                        {p.full_name} ({p.employee_code})
                      </option>
                    ))}
                </select>
              </div>

              <div>
                <label className="block text-[11px] font-mono text-faint mb-1.5">RATING</label>
                <select
                  value={rating}
                  onChange={(e) => setRating(e.target.value)}
                  className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                >
                  <option value="5">5 - Outstanding</option>
                  <option value="4">4 - Exceeds Expectations</option>
                  <option value="3">3 - Meets Expectations</option>
                  <option value="2">2 - Needs Improvement</option>
                  <option value="1">1 - Unsatisfactory</option>
                </select>
              </div>

              <div>
                <label className="block text-[11px] font-mono text-faint mb-1.5">FEEDBACK CONTENT (ANONYMOUS)</label>
                <textarea
                  placeholder="Provide objective performance observations..."
                  value={feedbackText}
                  onChange={(e) => setFeedbackText(e.target.value)}
                  rows={4}
                  className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60 resize-none"
                />
              </div>

              <AuroraButton type="submit" className="w-full py-2.5 text-xs">
                Submit Review Anonymously
              </AuroraButton>
            </form>
          ) : (
            <div className="text-xs text-faint py-8 text-center flex flex-col items-center justify-center gap-2">
              <span>🔒 Submissions Locked</span>
              <span className="text-[10px]">Requires performance:CREATE clearance.</span>
            </div>
          )}
        </GlassCard>
      </div>
    </div>
  );
}
