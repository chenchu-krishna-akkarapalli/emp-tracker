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
import type { InternDto } from "../../types";

export function InternsView() {
  const [interns, setInterns] = useState<InternDto[]>([]);
  const [toast, setToast] = useState<Toast>(null);
  const [loading, setLoading] = useState(false);
  const [actioning, setActioning] = useState<string | null>(null);

  // Form states (Create & Update)
  const [showForm, setShowForm] = useState(false);
  const [editingIntern, setEditingIntern] = useState<InternDto | null>(null);
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [startDate, setStartDate] = useState("");
  const [endDate, setEndDate] = useState("");
  const [status, setStatus] = useState("Interning");

  // Selected intern for dynamic detail viewing (Autodesk UUID design simulation)
  const [selectedInternId, setSelectedInternId] = useState<string | null>(null);

  const loadInterns = async () => {
    setLoading(true);
    try {
      const data = await transport.getInterns();
      setInterns(data);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadInterns().catch(() => {});
  }, []);

  const handleCreateOrUpdate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name || !email || !startDate || !endDate) {
      setToast({ kind: "err", text: "Please enter all fields." });
      return;
    }
    setActioning("form-submit");
    setToast(null);
    try {
      if (editingIntern) {
        await transport.updateIntern(editingIntern.id, name, email, startDate, endDate, status);
        setToast({ kind: "ok", text: "Intern record updated successfully." });
      } else {
        const id = await transport.createIntern(name, email, startDate, endDate);
        setToast({ kind: "ok", text: `Intern registered successfully. ID: ${id}` });
      }
      resetForm();
      await loadInterns();
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setActioning(null);
    }
  };

  const handleConvert = async (internId: string) => {
    setActioning(internId);
    setToast(null);
    try {
      const res = await transport.convertInternToEmployee(internId);
      setToast({
        kind: "ok",
        text: `Intern converted to active Employee! Code: ${res.employee_code} (credentials sent via Gmail)`,
      });
      await loadInterns();
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setActioning(null);
    }
  };

  const handleDelete = async (internId: string) => {
    if (!confirm("Are you sure you want to remove this intern?")) return;
    setActioning(`delete-${internId}`);
    setToast(null);
    try {
      await transport.deleteIntern(internId);
      setToast({ kind: "ok", text: "Intern record deleted." });
      await loadInterns();
      if (selectedInternId === internId) setSelectedInternId(null);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setActioning(null);
    }
  };

  const openEdit = (intern: InternDto) => {
    setEditingIntern(intern);
    setName(intern.name);
    setEmail(intern.email);
    setStartDate(intern.start_date);
    setEndDate(intern.end_date);
    setStatus(intern.status);
    setShowForm(true);
  };

  const resetForm = () => {
    setEditingIntern(null);
    setName("");
    setEmail("");
    setStartDate("");
    setEndDate("");
    setStatus("Interning");
    setShowForm(false);
  };

  // Calculate remaining time in days
  const getRemainingDays = (endStr: string) => {
    const end = new Date(endStr);
    const today = new Date();
    const diff = end.getTime() - today.getTime();
    const days = Math.ceil(diff / (1000 * 60 * 60 * 24));
    return days > 0 ? days : 0;
  };

  // Selected intern details matching the selected UUID
  const selectedIntern = interns.find((i) => i.id.toString() === selectedInternId);

  return (
    <div className="max-w-[1100px] space-y-6">
      {/* Header Tiles */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile
          label="ACTIVE INTERNS"
          value={String(interns.filter((i) => i.status === "Interning" || i.status === "Extended").length)}
          aux={<Chip tone="cyan">In Placement</Chip>}
        />
        <KpiTile
          label="CONVERTED INTERNS"
          value={String(interns.filter((i) => i.status === "Converted").length)}
          aux={<Chip tone="mint">Successfully Hired</Chip>}
        />
        <KpiTile
          label="TOTAL ENROLLMENT"
          value={String(interns.length)}
          aux={<Chip tone="dim">Parity Seeded</Chip>}
        />
      </div>

      <ToastBox toast={toast} />

      {/* Main Panel grid split for Dynamic Detail View (Autodesk model) */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        <div className={selectedInternId ? "lg:col-span-2 space-y-4" : "lg:col-span-3 space-y-4"}>
          <GlassCard className="p-5 space-y-4">
            <div className="flex items-center justify-between">
              <div>
                <h3 className="font-display text-[16px] font-semibold">Intern Registry</h3>
                <p className="text-[11.5px] text-faint">ACID-secured time period tracking and conversion.</p>
              </div>
              <AuroraButton onClick={() => { resetForm(); setShowForm(true); }} className="h-9 px-4 text-xs">
                Add Intern
              </AuroraButton>
            </div>

            {loading ? (
              <div className="text-sm text-dim p-4 animate-pulse">Loading interns from SQLite...</div>
            ) : interns.length === 0 ? (
              <div className="text-sm text-dim p-4">No interns currently registered.</div>
            ) : (
              <div className="space-y-3">
                {interns.map((intern) => {
                  return (
                    <div
                      key={intern.id.toString()}
                      onClick={() => setSelectedInternId(intern.id.toString())}
                      className={`flex flex-col md:flex-row md:items-center justify-between p-4 rounded-xl border transition cursor-pointer hover:border-cyan/40 ${
                        selectedInternId === intern.id.toString()
                          ? "border-cyan/50 bg-cyan/5"
                          : "border-line bg-glass"
                      }`}
                    >
                      <div className="space-y-1">
                        <div className="flex items-center gap-2">
                          <span className="font-display text-[14px] font-semibold">{intern.name}</span>
                          <Chip
                            tone={
                              intern.status === "Converted"
                                ? "mint"
                                : intern.status === "Extended"
                                ? "cyan"
                                : intern.status === "Terminated"
                                ? "rose"
                                : "dim"
                            }
                          >
                            {intern.status}
                          </Chip>
                        </div>
                        <div className="text-[11.5px] text-faint font-mono">
                          UUID: <span className="text-dim">{intern.id.toString().substring(0, 18)}...</span>
                        </div>
                        <div className="text-[12px] text-dim">
                          Period: {intern.start_date} to {intern.end_date}
                        </div>
                      </div>

                      <div className="flex items-center gap-2 mt-3 md:mt-0" onClick={(e) => e.stopPropagation()}>
                        <GhostButton onClick={() => openEdit(intern)} className="h-8 px-3 text-xs">
                          Edit/Extend
                        </GhostButton>
                        {intern.status !== "Converted" && (
                          <AuroraButton
                            disabled={actioning === intern.id.toString()}
                            onClick={() => handleConvert(intern.id.toString())}
                            className="h-8 px-3 text-xs"
                          >
                            {actioning === intern.id.toString() ? "Converting..." : "Convert"}
                          </AuroraButton>
                        )}
                        <GhostButton
                          disabled={actioning === `delete-${intern.id.toString()}`}
                          onClick={() => handleDelete(intern.id.toString())}
                          className="h-8 px-2 text-xs text-rose hover:bg-rose/10"
                        >
                          Delete
                        </GhostButton>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </GlassCard>
        </div>

        {/* Dynamic Detail Panel (Autodesk design pattern) */}
        {selectedInternId && selectedIntern && (
          <div className="space-y-4">
            <GlassCard className="p-5 space-y-4 border-cyan/30">
              <div className="flex items-start justify-between">
                <div>
                  <div className="text-[10px] font-mono tracking-wider text-faint">DYNAMIC RESOURCE (UUID)</div>
                  <h3 className="font-display text-[15px] font-semibold mt-1">Resource Details</h3>
                </div>
                <button
                  onClick={() => setSelectedInternId(null)}
                  className="text-faint hover:text-ink text-xs font-mono"
                >
                  ✕ CLOSE
                </button>
              </div>

              <div className="space-y-3.5 text-[13px] border-t border-line pt-3">
                <div>
                  <span className="text-[11px] text-faint block">FULL NAME</span>
                  <span className="font-semibold">{selectedIntern.name}</span>
                </div>
                <div>
                  <span className="text-[11px] text-faint block">EMAIL</span>
                  <span className="font-mono text-cyan">{selectedIntern.email}</span>
                </div>
                <div>
                  <span className="text-[11px] text-faint block">UUID RESOURCE ROUTE</span>
                  <span className="font-mono text-[11px] text-dim select-all">/people/interns/{selectedIntern.id}</span>
                </div>
                <div className="grid grid-cols-2 gap-2">
                  <div>
                    <span className="text-[11px] text-faint block">START DATE</span>
                    <span className="text-dim">{selectedIntern.start_date}</span>
                  </div>
                  <div>
                    <span className="text-[11px] text-faint block">END DATE</span>
                    <span className="text-dim">{selectedIntern.end_date}</span>
                  </div>
                </div>
                <div>
                  <span className="text-[11px] text-faint block">STATUS</span>
                  <Chip
                    tone={
                      selectedIntern.status === "Converted"
                        ? "mint"
                        : selectedIntern.status === "Extended"
                        ? "cyan"
                        : "dim"
                    }
                  >
                    {selectedIntern.status}
                  </Chip>
                </div>

                {selectedIntern.status !== "Converted" && (
                  <div className="bg-glasshi/30 rounded-xl p-3 border border-line">
                    <span className="text-[11px] text-faint block">REMAINING WORK TIME</span>
                    <div className="flex items-baseline gap-1 mt-1">
                      <span className="text-2xl font-semibold text-cyan">
                        {getRemainingDays(selectedIntern.end_date)}
                      </span>
                      <span className="text-xs text-dim">days remaining</span>
                    </div>
                  </div>
                )}
              </div>
            </GlassCard>
          </div>
        )}
      </div>

      {/* Add / Edit Form Modal */}
      {showForm && (
        <div className="fixed inset-0 bg-void/70 grid place-items-center z-50 p-4 backdrop-blur-sm">
          <div className="glass rounded-3xl p-6 w-full max-w-[480px] space-y-4 border border-line">
            <h3 className="font-display text-[16px] font-semibold">
              {editingIntern ? "Extend / Update Intern Period" : "Register New Intern"}
            </h3>

            <form onSubmit={handleCreateOrUpdate} className="space-y-4">
              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">FULL NAME</span>
                <input
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  className="w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/50"
                  placeholder="e.g. David Miller"
                />
              </label>

              <label className="block space-y-1.5">
                <span className="text-[11px] font-mono tracking-wider text-faint">EMAIL</span>
                <input
                  value={email}
                  type="email"
                  onChange={(e) => setEmail(e.target.value)}
                  className="w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/50"
                  placeholder="e.g. david.miller@gmail.com"
                />
              </label>

              <div className="grid grid-cols-2 gap-3">
                <label className="block space-y-1.5">
                  <span className="text-[11px] font-mono tracking-wider text-faint">START DATE</span>
                  <input
                    value={startDate}
                    type="date"
                    onChange={(e) => setStartDate(e.target.value)}
                    className="w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/50"
                  />
                </label>
                <label className="block space-y-1.5">
                  <span className="text-[11px] font-mono tracking-wider text-faint">END DATE</span>
                  <input
                    value={endDate}
                    type="date"
                    onChange={(e) => setEndDate(e.target.value)}
                    className="w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/50"
                  />
                </label>
              </div>

              {editingIntern && (
                <label className="block space-y-1.5">
                  <span className="text-[11px] font-mono tracking-wider text-faint">STATUS</span>
                  <select
                    value={status}
                    onChange={(e) => setStatus(e.target.value)}
                    className="w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/50"
                  >
                    <option value="Interning">Interning</option>
                    <option value="Extended">Extended</option>
                    <option value="Terminated">Terminated</option>
                  </select>
                </label>
              )}

              <div className="flex gap-2 justify-end pt-2">
                <GhostButton onClick={resetForm} className="h-10 px-4 text-sm">
                  Cancel
                </GhostButton>
                <AuroraButton disabled={actioning === "form-submit"} className="h-10 px-5 text-sm">
                  {editingIntern ? "Update Intern" : "Register Intern"}
                </AuroraButton>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
}
