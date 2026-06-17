import { useState, useEffect } from "react";
import { GlassCard, Chip, KpiTile, AuroraButton, ToastBox, type Toast } from "../../components/ui";
import { RadialGauge } from "../../components/charts";
import { transport } from "../../lib/transport";
import type { SurveyDto, PeerRecognitionDto, SessionDto } from "../../types";

export function PulseSurveyConsole() {
  const [activeTab, setActiveTab] = useState<"survey" | "recognition">("survey");
  const [, setSurveys] = useState<SurveyDto[]>([]);
  const [activeSurveyId, setActiveSurveyId] = useState<number | null>(null);
  const [responses, setResponses] = useState<number[]>([]);
  const [rating, setRating] = useState<number>(9);

  // Recognition feed state
  const [recognitions, setRecognitions] = useState<PeerRecognitionDto[]>([]);
  const [recipient, setRecipient] = useState("");
  const [badge, setBadge] = useState<string>("Team Player");
  const [message, setMessage] = useState("");

  const [session, setSession] = useState<SessionDto | null>(null);
  const [toast, setToast] = useState<Toast>(null);

  const loadData = async () => {
    try {
      const s = await transport.currentSession();
      setSession(s);

      const survs = await transport.getActiveSurveys();
      setSurveys(survs);
      let targetSurveyId: number | null = null;
      if (survs.length > 0) {
        targetSurveyId = Number(survs[0].id);
        setActiveSurveyId(targetSurveyId);
      }

      if (targetSurveyId !== null) {
        const resps = await transport.getSurveyResponses(targetSurveyId);
        const parsedRatings = resps.map(r => {
          try {
            const obj = JSON.parse(r);
            return typeof obj.rating === 'number' ? obj.rating : Number(r);
          } catch {
            return Number(r);
          }
        }).filter(val => !isNaN(val));
        setResponses(parsedRatings);
      }

      const recs = await transport.getRecognitionFeed();
      setRecognitions(recs);
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load engagement data." });
    }
  };

  useEffect(() => {
    loadData();
  }, []);

  const handleSubmitSurvey = async (e: React.FormEvent) => {
    e.preventDefault();
    if (activeSurveyId === null) {
      setToast({ kind: "err", text: "No active survey available to submit to." });
      return;
    }

    try {
      await transport.submitSurveyResponse(activeSurveyId, rating, "");
      setToast({ kind: "ok", text: "Survey response recorded anonymously. Cohort updated." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to submit survey response." });
    }
  };

  const handleCreateRecognition = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!recipient || !message) {
      setToast({ kind: "err", text: "Please supply recipient code and recognition message." });
      return;
    }

    try {
      await transport.publishPeerRecognition(recipient.toUpperCase(), badge, message);
      setRecipient("");
      setMessage("");
      setToast({ kind: "ok", text: "Peer recognition badge published to corporate feed." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to publish peer recognition." });
    }
  };

  // eNPS calculations: Promoter (9-10), Detractor (0-6), Passive (7-8)
  const calculateEnps = () => {
    if (responses.length < 5) return { enps: 0, promoters: 0, detractors: 0, passives: 0 };
    const promotersCount = responses.filter(r => r >= 9).length;
    const detractorsCount = responses.filter(r => r <= 6).length;
    const passivesCount = responses.filter(r => r === 7 || r === 8).length;
    const total = responses.length;
    
    const enps = Math.round(((promotersCount - detractorsCount) / total) * 100);
    return {
      enps,
      promoters: Math.round((promotersCount / total) * 100),
      detractors: Math.round((detractorsCount / total) * 100),
      passives: Math.round((passivesCount / total) * 100)
    };
  };

  const { enps, promoters, detractors, passives } = calculateEnps();
  const cohortUnlocked = responses.length >= 5;

  const canCreateSurvey = session?.permissions.includes("engagement:CREATE");

  return (
    <div className="max-w-[1100px] space-y-6">
      <div className="flex items-center justify-between border-b border-line pb-4">
        <div>
          <h1 className="font-display text-xl font-bold text-ink">Pulse Surveys & Peer Recognition</h1>
          <p className="text-xs text-dim mt-1">Submit anonymous feedback polls, track eNPS sentiment indexes, and congratulate peers.</p>
        </div>
        <div className="flex bg-glass rounded-xl p-1 border border-line">
          <button
            onClick={() => setActiveTab("survey")}
            className={`px-4 py-1.5 text-xs font-semibold rounded-lg transition-all ${
              activeTab === "survey" ? "bg-cyan/15 text-cyan" : "text-faint hover:text-ink"
            }`}
          >
            eNPS Surveys
          </button>
          <button
            onClick={() => setActiveTab("recognition")}
            className={`px-4 py-1.5 text-xs font-semibold rounded-lg transition-all ${
              activeTab === "recognition" ? "bg-cyan/15 text-cyan" : "text-faint hover:text-ink"
            }`}
          >
            Peer Recognition Feed
          </button>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile
          label="EMPLOYEE NET PROMOTER SCORE"
          value={cohortUnlocked ? `${enps > 0 ? "+" : ""}${enps}` : "LOCKED"}
          tone={cohortUnlocked ? (enps >= 30 ? "mint" : enps >= 0 ? "amber" : "rose") : "dim"}
          pii={true}
          aux={
            <Chip tone={cohortUnlocked ? "mint" : "amber"}>
              {cohortUnlocked ? "COHORT COMPLIANT" : "PENDING COHORT OF 5"}
            </Chip>
          }
        />
        <KpiTile label="TOTAL SURVEY COHORT SIZE" value={`${responses.length} Submissions`} tone="cyan" />
        <KpiTile label="BADGES DECORATED" value={`${recognitions.length} Badges`} tone="violet" />
      </div>

      <ToastBox toast={toast} />

      {activeTab === "survey" ? (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
          <GlassCard className="p-5 lg:col-span-2 flex flex-col justify-between space-y-5">
            <div>
              <div className="flex items-center justify-between mb-2 flex-wrap gap-2">
                <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Active Sentiment Index Radar</h2>
                {canCreateSurvey ? (
                  <button className="px-2.5 py-1 rounded-lg border border-cyan/40 bg-cyan/15 text-cyan text-[10px] font-semibold flex items-center gap-1 hover:bg-cyan/25">
                    + New Survey
                  </button>
                ) : (
                  <button
                    className="px-2.5 py-1 rounded-lg border border-line text-dim opacity-45 cursor-not-allowed text-[10px] font-semibold flex items-center gap-1 hover:bg-glasshi"
                    title="Requires EngagementClearance::CREATE_SURVEYS"
                    disabled
                  >
                    🔒 + New Survey (Requires engagement:CREATE)
                  </button>
                )}
              </div>
              <p className="text-[11px] text-dim leading-relaxed mb-4">
                To protect individual identity, eNPS metrics are locked until at least 5 employees submit their survey responses.
              </p>
            </div>

            {cohortUnlocked ? (
              <div className="flex flex-col md:flex-row items-center justify-around gap-6 py-4">
                <RadialGauge
                  percent={((enps + 100) / 200) * 100} // Map -100..100 to 0..100
                  value={`${enps > 0 ? "+" : ""}${enps}`}
                  sub="eNPS SCORE"
                  size={170}
                  label="Employee Net Promoter Score Gauge"
                />
                
                <div className="space-y-3 font-mono text-[11px] text-dim w-full max-w-[240px]">
                  <div className="flex justify-between items-center border-b border-line pb-1.5">
                    <span className="text-mint">PROMOTERS (9-10)</span>
                    <span className="text-ink font-bold">{promoters}%</span>
                  </div>
                  <div className="flex justify-between items-center border-b border-line pb-1.5">
                    <span className="text-amber">PASSIVES (7-8)</span>
                    <span className="text-ink font-bold">{passives}%</span>
                  </div>
                  <div className="flex justify-between items-center border-b border-line pb-1.5">
                    <span className="text-rose">DETRACTORS (0-6)</span>
                    <span className="text-ink font-bold">{detractors}%</span>
                  </div>
                </div>
              </div>
            ) : (
              <div className="border border-line border-dashed rounded-2xl p-8 flex flex-col items-center justify-center text-center space-y-3 bg-glasshi/10 my-4">
                <span className="text-[26px]">🔒</span>
                <h3 className="font-semibold text-xs text-ink">Metrics Locked For Anonymity Scoping</h3>
                <p className="text-[10px] text-dim max-w-[340px]">
                  Only {responses.length} responses are registered. Submit a response using the form on the right to reach 5 and unlock eNPS metrics.
                </p>
              </div>
            )}

            {cohortUnlocked && enps < 10 && (
              <div className="border border-rose/35 bg-rose/5 p-4 rounded-xl space-y-1">
                <h4 className="text-xs font-semibold text-rose font-mono uppercase tracking-wider">Sentiment Variance Alert</h4>
                <p className="text-[10px] text-dim">
                  A sudden detractor spike has been flagged. Check shift schedules or recent payroll revisions for potential correlation.
                </p>
              </div>
            )}
          </GlassCard>

          <GlassCard className="p-5 space-y-4">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Anonymous Survey Form</h2>
            <form onSubmit={handleSubmitSurvey} className="space-y-4">
              <div className="space-y-2">
                <span className="block text-[11px] font-mono text-faint uppercase leading-relaxed">
                  How likely are you to recommend our workspace to others? (0-10)
                </span>
                
                <div className="flex justify-between text-xs text-faint font-mono">
                  <span>0 (Extremely Unlikely)</span>
                  <span>10 (Extremely Likely)</span>
                </div>
                
                <input
                  type="range"
                  min="0"
                  max="10"
                  value={rating}
                  onChange={(e) => setRating(parseInt(e.target.value))}
                  className="w-full h-1.5 bg-glasshi rounded-lg appearance-none cursor-pointer accent-cyan"
                />
                
                <div className="text-center font-mono text-[16px] font-bold text-cyan py-1">
                  Selected Rating: {rating}
                </div>
              </div>

              <div className="border border-line/50 bg-glass/25 p-3 rounded-xl space-y-1 text-[10px] text-dim leading-relaxed">
                <span className="font-mono text-faint uppercase block text-[8px] tracking-wider">Secure Scrubber Active</span>
                No employee profile mapping or tracking markers will be committed to the survey database.
              </div>

              <AuroraButton type="submit" className="w-full py-2.5 text-xs">
                Submit Anonymous Answer
              </AuroraButton>
            </form>
          </GlassCard>
        </div>
      ) : (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
          <GlassCard className="p-5 lg:col-span-2 space-y-4">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Peer Recognition Feed</h2>
            <div className="space-y-3.5 max-h-[500px] overflow-y-auto pr-1">
              {recognitions.map(r => (
                <div key={r.id.toString()} className="border border-line/60 bg-glass/10 p-4 rounded-xl flex gap-3">
                  <div className="text-[20px] pt-1">
                    {r.badge_type === "Team Player" ? "🤝" : r.badge_type === "Code Craftsman" ? "💻" : r.badge_type === "Customer First" ? "👑" : "💡"}
                  </div>
                  <div className="space-y-1 flex-1">
                    <div className="flex justify-between items-center text-[10px] font-mono text-faint">
                      <span>{r.sender_name} → {r.recipient_name}</span>
                      <span>{r.created_at.split("T")[0]}</span>
                    </div>
                    <div className="flex items-center gap-1.5 mt-0.5">
                      <Chip tone="violet">{r.badge_type.toUpperCase()}</Chip>
                    </div>
                    <p className="text-[12px] text-dim mt-1.5 leading-relaxed" data-pii>"{r.message}"</p>
                  </div>
                </div>
              ))}
            </div>
          </GlassCard>

          <GlassCard className="p-5 space-y-4">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Submit Peer Recognition</h2>
            <form onSubmit={handleCreateRecognition} className="space-y-4">
              <div>
                <label className="block text-[11px] font-mono text-faint mb-1.5">COLLEAGUE CODE</label>
                <input
                  type="text"
                  placeholder="e.g. EMP-3000"
                  value={recipient}
                  onChange={(e) => setRecipient(e.target.value)}
                  className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                />
              </div>
              <div>
                <label className="block text-[11px] font-mono text-faint mb-1.5">DECORATION BADGE</label>
                <select
                  value={badge}
                  onChange={(e) => setBadge(e.target.value)}
                  className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink outline-none focus:border-cyan/60"
                >
                  <option value="Team Player" className="bg-void text-ink">Team Player 🤝</option>
                  <option value="Code Craftsman" className="bg-void text-ink">Code Craftsman 💻</option>
                  <option value="Customer First" className="bg-void text-ink">Customer First 👑</option>
                  <option value="Innovator" className="bg-void text-ink">Innovator 💡</option>
                </select>
              </div>
              <div>
                <label className="block text-[11px] font-mono text-faint mb-1.5">RECOGNITION MESSAGE</label>
                <textarea
                  placeholder="Tell your team lead or colleague why they did a great job..."
                  value={message}
                  onChange={(e) => setMessage(e.target.value)}
                  rows={4}
                  className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60 resize-none"
                />
              </div>
              <AuroraButton type="submit" className="w-full py-2.5 text-xs">
                Publish Recognition
              </AuroraButton>
            </form>
          </GlassCard>
        </div>
      )}
    </div>
  );
}
