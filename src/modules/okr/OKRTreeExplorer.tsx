import { useState, useEffect } from "react";
import { GlassCard, KpiTile, AuroraButton, ToastBox, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { OkrObjectiveDto, OkrKeyResultDto, SessionDto } from "../../types";

export function OKRTreeExplorer() {
  const [objectives, setObjectives] = useState<OkrObjectiveDto[]>([]);
  const [krs, setKrs] = useState<OkrKeyResultDto[]>([]);
  const [selectedObjectiveId, setSelectedObjectiveId] = useState<number | null>(null);
  const [session, setSession] = useState<SessionDto | null>(null);

  // Form states - KR checkin
  const [selectedKrId, setSelectedKrId] = useState("");
  const [checkinValue, setCheckinValue] = useState("");
  const [notes, setNotes] = useState("");
  const [toast, setToast] = useState<Toast>(null);

  // Form states - New Objective
  const [showAddObj, setShowAddObj] = useState(false);
  const [newObjTitle, setNewObjTitle] = useState("");
  const [newObjWeight, setNewObjWeight] = useState("100");

  const loadData = async () => {
    try {
      const s = await transport.currentSession();
      setSession(s);

      const objs = await transport.getOkrObjectiveTree();
      setObjectives(objs);

      if (objs.length > 0) {
        const defaultObjId = Number(objs[0].id);
        setSelectedObjectiveId(defaultObjId);
        const childKrs = await transport.getKeyResultDetails(defaultObjId);
        setKrs(childKrs);
        if (childKrs.length > 0) {
          setSelectedKrId(childKrs[0].id.toString());
        }
      }
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load OKR data." });
    }
  };

  useEffect(() => {
    loadData();
  }, []);

  const handleObjectiveSelect = async (objId: number) => {
    setSelectedObjectiveId(objId);
    try {
      const childKrs = await transport.getKeyResultDetails(objId);
      setKrs(childKrs);
      if (childKrs.length > 0) {
        setSelectedKrId(childKrs[0].id.toString());
      } else {
        setSelectedKrId("");
      }
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load child Key Results." });
    }
  };

  const handleCheckin = async (e: React.FormEvent) => {
    e.preventDefault();
    const val = parseFloat(checkinValue);
    const kr = krs.find(k => k.id.toString() === selectedKrId);
    if (!kr || isNaN(val) || val < kr.start_value || val > kr.target_value) {
      setToast({ kind: "err", text: `Value must be between ${kr?.start_value ?? 0} and ${kr?.target_value ?? 100}.` });
      return;
    }

    try {
      await transport.registerKrCheckin(Number(selectedKrId), val, notes);
      setCheckinValue("");
      setNotes("");
      setToast({ kind: "ok", text: "Key Result check-in recorded. Cascading Objective progress recalculated." });
      
      // Reload active objective details
      if (selectedObjectiveId !== null) {
        handleObjectiveSelect(selectedObjectiveId);
      }
      
      // Reload overall tree to get recalculated objective progress
      const objs = await transport.getOkrObjectiveTree();
      setObjectives(objs);
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to record check-in." });
    }
  };

  const handleCreateObjective = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newObjTitle || !newObjWeight) {
      setToast({ kind: "err", text: "Please populate all fields." });
      return;
    }
    const weightVal = parseInt(newObjWeight);
    if (isNaN(weightVal) || weightVal <= 0) {
      setToast({ kind: "err", text: "Weight must be a positive number." });
      return;
    }

    try {
      const ownerId = session ? Number(session.employee_id) : 1;
      await transport.createOkrObjective(newObjTitle, weightVal, ownerId);
      setNewObjTitle("");
      setShowAddObj(false);
      setToast({ kind: "ok", text: "Objective created successfully and logged." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to create objective." });
    }
  };

  const overallProgress = objectives.length
    ? Math.round(objectives.reduce((sum, o) => sum + o.progress, 0) / objectives.length)
    : 0;

  const canCreateObj = session?.permissions.includes("okr:CREATE");

  return (
    <div className="max-w-[1100px] space-y-6">
      <div className="flex items-center justify-between border-b border-line pb-4">
        <div>
          <h1 className="font-display text-xl font-bold text-ink">Cascading OKR Tree Explorer</h1>
          <p className="text-xs text-dim mt-1">Navigate organizational hierarchies, log Key Result check-ins, and track progress slip.</p>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="OVERALL STRATEGIC PROGRESS" value={`${overallProgress}%`} tone="cyan" />
        <KpiTile label="ACTIVE STRATEGIC OBJECTIVES" value={`${objectives.length} Objectives`} tone="mint" />
        <KpiTile label="DEVIATING KEY RESULTS" value="0 At Risk" tone="mint" />
      </div>

      <ToastBox toast={toast} />

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        <GlassCard className="p-5 lg:col-span-2 space-y-6">
          <div className="flex items-center justify-between flex-wrap gap-2">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Alignment Tree</h2>
            <div className="flex items-center gap-2">
              {objectives.map(o => (
                <button
                  key={o.id.toString()}
                  onClick={() => handleObjectiveSelect(Number(o.id))}
                  className={`px-3 py-1 text-xs font-mono rounded-lg border transition-all ${
                    selectedObjectiveId === Number(o.id)
                      ? "border-cyan/40 bg-cyan/10 text-cyan"
                      : "border-line text-faint hover:text-ink"
                  }`}
                >
                  OBJ-{o.id.toString()}
                </button>
              ))}
              {canCreateObj ? (
                <button
                  onClick={() => setShowAddObj(!showAddObj)}
                  className="px-2.5 py-1 rounded-lg border border-cyan/40 bg-cyan/15 text-cyan text-[10px] font-semibold flex items-center gap-1 hover:bg-cyan/25"
                >
                  + OBJ
                </button>
              ) : (
                <button
                  className="px-2.5 py-1 rounded-lg border border-line text-dim opacity-45 cursor-not-allowed text-[10px] font-semibold flex items-center gap-1 hover:bg-glasshi"
                  title="Requires OkrClearance::CREATE_OBJECTIVES"
                  disabled
                >
                  🔒 + OBJ (Requires okr:CREATE)
                </button>
              )}
            </div>
          </div>

          {showAddObj && (
            <GlassCard className="p-4 border border-cyan/30 bg-cyan/5 space-y-3">
              <h3 className="font-semibold text-xs text-ink">Add New Objective</h3>
              <form onSubmit={handleCreateObjective} className="flex gap-3 items-end">
                <div className="flex-1">
                  <label className="block text-[9px] font-mono text-faint mb-1">TITLE</label>
                  <input
                    type="text"
                    value={newObjTitle}
                    onChange={(e) => setNewObjTitle(e.target.value)}
                    placeholder="e.g. Optimize local sync caching"
                    className="w-full rounded-lg border border-line bg-glass px-2.5 py-1.5 text-xs text-ink outline-none"
                  />
                </div>
                <div className="w-20">
                  <label className="block text-[9px] font-mono text-faint mb-1">WEIGHT</label>
                  <input
                    type="number"
                    value={newObjWeight}
                    onChange={(e) => setNewObjWeight(e.target.value)}
                    className="w-full rounded-lg border border-line bg-glass px-2.5 py-1.5 text-xs text-ink outline-none"
                  />
                </div>
                <button
                  type="submit"
                  className="px-3 py-1.5 bg-cyan/20 text-cyan rounded-lg text-xs font-semibold hover:bg-cyan/30"
                >
                  Save
                </button>
              </form>
            </GlassCard>
          )}

          {selectedObjectiveId !== null && objectives.filter(o => Number(o.id) === selectedObjectiveId).map(obj => (
            <div key={obj.id.toString()} className="space-y-4">
              <div className="border border-cyan/35 bg-cyan/5 p-4 rounded-xl space-y-3">
                <div className="flex justify-between items-start">
                  <div>
                    <span className="text-[10px] font-mono text-cyan uppercase tracking-wider">Objective</span>
                    <h3 className="font-semibold text-sm text-ink mt-0.5">{obj.title}</h3>
                    <p className="text-[10px] text-dim mt-1">Target Year: {obj.target_year} · Q{obj.target_quarter}</p>
                  </div>
                  <div className="text-right">
                    <span className="text-[17px] font-mono font-bold text-cyan">{obj.progress}%</span>
                    <span className="block text-[8px] text-faint font-mono">ROLLED-UP PROGRESS</span>
                  </div>
                </div>
                <div className="h-1.5 w-full bg-glasshi rounded-full overflow-hidden">
                  <div className="h-full bg-cyan" style={{ width: `${obj.progress}%` }} />
                </div>
              </div>

              <div className="pl-6 space-y-3 relative border-l border-line/60">
                <h4 className="text-[11px] font-mono text-faint uppercase tracking-wider mb-2">Child Key Results</h4>
                {krs.length === 0 ? (
                  <p className="text-xs text-faint">No child Key Results linked.</p>
                ) : (
                  krs.map(kr => {
                    const progressVal = Math.round(kr.progress);
                    return (
                      <div key={kr.id.toString()} className="border border-line/60 bg-glass/20 p-3.5 rounded-xl space-y-3">
                        <div className="flex justify-between items-start">
                          <div>
                            <h5 className="font-semibold text-xs text-ink">{kr.title}</h5>
                            <span className="text-[9px] font-mono text-faint mt-1 block">
                              Target: {kr.target_value} · Current: {kr.current_value} · Weight: {kr.weight}%
                            </span>
                          </div>
                          <div className="flex flex-col items-end">
                            <span className="text-xs font-mono font-bold text-dim mt-1">{progressVal}% Done</span>
                          </div>
                        </div>
                        <div className="h-1 w-full bg-glasshi rounded-full overflow-hidden">
                          <div className="h-full bg-mint" style={{ width: `${progressVal}%` }} />
                        </div>
                      </div>
                    );
                  })
                )}
              </div>
            </div>
          ))}
        </GlassCard>

        <GlassCard className="p-5 space-y-4">
          <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Record KR Check-in</h2>
          <form onSubmit={handleCheckin} className="space-y-4">
            <div>
              <label className="block text-[11px] font-mono text-faint mb-1.5">KEY RESULT TARGET</label>
              <select
                value={selectedKrId}
                onChange={(e) => setSelectedKrId(e.target.value)}
                className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink outline-none focus:border-cyan/60"
              >
                {krs.map(kr => (
                  <option key={kr.id.toString()} value={kr.id.toString()} className="bg-void text-ink">
                    KR-{kr.id.toString()}: {kr.title.substring(0, 32)}...
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-[11px] font-mono text-faint mb-1.5">NEW VALUE (MEASURED UNIT)</label>
              <input
                type="number"
                placeholder="e.g. 40"
                value={checkinValue}
                onChange={(e) => setCheckinValue(e.target.value)}
                className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
              />
            </div>
            <div>
              <label className="block text-[11px] font-mono text-faint mb-1.5">CHECK-IN NOTES</label>
              <textarea
                placeholder="Details of updates or blocking concerns..."
                value={notes}
                onChange={(e) => setNotes(e.target.value)}
                rows={3}
                className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60 resize-none"
              />
            </div>
            <AuroraButton type="submit" className="w-full py-2.5 text-xs">
              Commit Check-in
            </AuroraButton>
          </form>
        </GlassCard>
      </div>
    </div>
  );
}
