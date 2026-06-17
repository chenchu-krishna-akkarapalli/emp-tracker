import { useState, useEffect } from "react";
import { GlassCard, KpiTile, AuroraButton, ToastBox, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { OkrObjectiveDto, OkrKeyResultDto, OkrCheckinDto, SessionDto } from "../../types";

export function KRCheckinCascade() {
  const [objectives, setObjectives] = useState<OkrObjectiveDto[]>([]);
  const [selectedObjectiveId, setSelectedObjectiveId] = useState<string | null>(null);
  const [keyResults, setKeyResults] = useState<OkrKeyResultDto[]>([]);
  const [selectedKrId, setSelectedKrId] = useState<string | null>(null);
  const [checkins, setCheckins] = useState<OkrCheckinDto[]>([]);
  
  const [checkinValue, setCheckinValue] = useState("");
  const [checkinNotes, setCheckinNotes] = useState("");
  const [session, setSession] = useState<SessionDto | null>(null);
  const [toast, setToast] = useState<Toast>(null);

  const loadObjectives = async () => {
    try {
      const s = await transport.currentSession();
      setSession(s);

      const objs = await transport.getOkrObjectiveTree();
      setObjectives(objs);
      if (objs.length > 0 && !selectedObjectiveId) {
        setSelectedObjectiveId(objs[0].id.toString());
      }
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load OKRs." });
    }
  };

  useEffect(() => {
    loadObjectives();
  }, []);

  // Fetch key results when selected objective changes
  useEffect(() => {
    if (!selectedObjectiveId) return;
    const loadKeyResults = async () => {
      try {
        const krs = await transport.getKeyResultDetails(Number(selectedObjectiveId));
        setKeyResults(krs);
        if (krs.length > 0) {
          setSelectedKrId(krs[0].id.toString());
        } else {
          setSelectedKrId(null);
          setCheckins([]);
        }
      } catch (err: any) {
        setToast({ kind: "err", text: err.message || "Failed to load Key Results." });
      }
    };
    loadKeyResults();
  }, [selectedObjectiveId]);

  // Fetch checkins when selected key result changes
  useEffect(() => {
    if (!selectedKrId) return;
    const loadCheckins = async () => {
      try {
        const data = await transport.getRecentKrCheckins(Number(selectedKrId));
        setCheckins(data);
      } catch (err: any) {
        setToast({ kind: "err", text: err.message || "Failed to load checkins." });
      }
    };
    loadCheckins();
  }, [selectedKrId]);

  const handleCheckin = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedKrId || !checkinValue) {
      setToast({ kind: "err", text: "Please enter a check-in value." });
      return;
    }

    const val = parseFloat(checkinValue);
    if (isNaN(val)) {
      setToast({ kind: "err", text: "Value must be a valid number." });
      return;
    }

    try {
      await transport.registerKrCheckin(Number(selectedKrId), val, checkinNotes);
      setCheckinValue("");
      setCheckinNotes("");
      setToast({ kind: "ok", text: "Check-in registered successfully and cascaded to objectives." });
      
      // Reload checkins
      const data = await transport.getRecentKrCheckins(Number(selectedKrId));
      setCheckins(data);
      
      // Reload objectives to get updated progress
      const objs = await transport.getOkrObjectiveTree();
      setObjectives(objs);
      
      // Reload key results to get updated progress
      const krs = await transport.getKeyResultDetails(Number(selectedObjectiveId));
      setKeyResults(krs);
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to register check-in." });
    }
  };

  const selectedObjective = objectives.find(o => o.id.toString() === selectedObjectiveId);
  const selectedKr = keyResults.find(k => k.id.toString() === selectedKrId);
  const canCheckin = session?.permissions.includes("okr:CREATE") || session?.permissions.includes("okr:UPDATE");

  return (
    <div className="max-w-[1100px] space-y-6">
      <div>
        <h1 className="font-display text-xl font-bold text-ink">KR Check-in Cascade</h1>
        <p className="text-xs text-dim mt-1">Submit updates to key results to trigger dynamic, weighted progress rollups to objective trees.</p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="OBJECTIVES TRACKED" value={`${objectives.length}`} tone="cyan" />
        <KpiTile label="AVERAGE OKR PROGRESS" value={`${objectives.length > 0 ? (objectives.reduce((sum, o) => sum + o.progress, 0) / objectives.length).toFixed(1) : "0.0"}%`} tone="mint" />
        <KpiTile label="ACTIVE KEY RESULTS" value={`${keyResults.length}`} tone="violet" />
      </div>

      <ToastBox toast={toast} />

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        {/* Objectives Left Column */}
        <GlassCard className="p-5 space-y-4">
          <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Corporate Objectives</h2>
          <div className="space-y-2">
            {objectives.map((o) => (
              <button
                key={o.id.toString()}
                onClick={() => setSelectedObjectiveId(o.id.toString())}
                className={`w-full text-left p-3.5 rounded-xl border text-xs transition-all flex flex-col gap-1.5 ${
                  selectedObjectiveId === o.id.toString()
                    ? "bg-cyan/10 border-cyan text-ink"
                    : "bg-glass/20 border-line hover:border-dim text-dim"
                }`}
              >
                <span className="font-semibold leading-normal">{o.title}</span>
                <div className="flex justify-between items-center w-full mt-1">
                  <span className="text-[10px] text-faint font-mono">Q{o.target_quarter} {o.target_year}</span>
                  <span className="text-[11px] font-mono font-semibold text-cyan">{o.progress.toFixed(1)}%</span>
                </div>
              </button>
            ))}
          </div>
        </GlassCard>

        {/* Key Results & Cascade Middle Column */}
        <GlassCard className="p-5 space-y-4">
          <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Key Results</h2>
          {selectedObjective ? (
            <div className="space-y-3">
              <div className="text-[11px] font-mono text-faint mb-2">
                FOR: {selectedObjective.title}
              </div>
              {keyResults.length === 0 ? (
                <p className="text-xs text-faint">No key results defined for this objective.</p>
              ) : (
                keyResults.map((k) => (
                  <button
                    key={k.id.toString()}
                    onClick={() => setSelectedKrId(k.id.toString())}
                    className={`w-full text-left p-3.5 rounded-xl border text-xs transition-all flex flex-col gap-2 ${
                      selectedKrId === k.id.toString()
                        ? "bg-violet/10 border-violet text-ink"
                        : "bg-glass/20 border-line hover:border-dim text-dim"
                    }`}
                  >
                    <div className="flex justify-between items-start w-full">
                      <span className="font-semibold leading-normal">{k.title}</span>
                      <span className="text-[11px] font-mono font-semibold text-violet">{k.progress.toFixed(1)}%</span>
                    </div>

                    <div className="w-full bg-line/20 h-1.5 rounded-full overflow-hidden mt-1">
                      <div className="bg-violet h-full transition-all duration-300" style={{ width: `${k.progress}%` }} />
                    </div>

                    <div className="flex justify-between items-center text-[10px] text-faint font-mono">
                      <span>Start: {k.start_value}</span>
                      <span className="text-dim">Current: {k.current_value}</span>
                      <span>Target: {k.target_value}</span>
                    </div>
                  </button>
                ))
              )}
            </div>
          ) : (
            <p className="text-xs text-faint">Select an objective first.</p>
          )}
        </GlassCard>

        {/* Ticker & Check-in Form Right Column */}
        <div className="space-y-6">
          <GlassCard className="p-5 space-y-4">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Register Check-in</h2>
            {selectedKr ? (
              canCheckin ? (
                <form onSubmit={handleCheckin} className="space-y-4">
                  <div className="text-xs text-dim">
                    Updating: <span className="font-semibold text-ink">{selectedKr.title}</span>
                  </div>
                  <div>
                    <label className="block text-[11px] font-mono text-faint mb-1.5">
                      CURRENT VALUE (Target: {selectedKr.target_value})
                    </label>
                    <input
                      type="number"
                      step="any"
                      placeholder={`e.g. ${selectedKr.current_value}`}
                      value={checkinValue}
                      onChange={(e) => setCheckinValue(e.target.value)}
                      className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                    />
                  </div>
                  <div>
                    <label className="block text-[11px] font-mono text-faint mb-1.5">CHECK-IN NOTES</label>
                    <textarea
                      placeholder="Detail actions taken to achieve this progress..."
                      value={checkinNotes}
                      onChange={(e) => setCheckinNotes(e.target.value)}
                      rows={3}
                      className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60 resize-none"
                    />
                  </div>
                  <AuroraButton type="submit" className="w-full py-2.5 text-xs">
                    Commit Check-in & Cascade
                  </AuroraButton>
                </form>
              ) : (
                <div className="text-xs text-faint py-8 text-center flex flex-col items-center justify-center gap-2">
                  <span>🔒 Action Locked</span>
                  <span className="text-[10px]">Requires okr:CREATE clearance.</span>
                </div>
              )
            ) : (
              <p className="text-xs text-faint">Select a key result first.</p>
            )}
          </GlassCard>

          <GlassCard className="p-5 space-y-4">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Recent Updates</h2>
            {checkins.length === 0 ? (
              <p className="text-xs text-faint">No check-ins recorded for this key result.</p>
            ) : (
              <div className="space-y-3 max-h-[200px] overflow-y-auto pr-1">
                {checkins.map((c) => (
                  <div key={c.id.toString()} className="border border-line/35 bg-glass/10 p-3 rounded-xl text-xs space-y-1">
                    <div className="flex justify-between items-center">
                      <span className="font-semibold text-dim">{c.checked_in_name}</span>
                      <span className="font-mono text-faint text-[10px]">
                        Value: <span className="text-cyan font-bold">{c.value}</span>
                      </span>
                    </div>
                    {c.notes && <p className="text-dim italic">"{c.notes}"</p>}
                  </div>
                ))}
              </div>
            )}
          </GlassCard>
        </div>
      </div>
    </div>
  );
}
