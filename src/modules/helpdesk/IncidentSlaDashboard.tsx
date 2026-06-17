import { useState, useEffect } from "react";
import { GlassCard, Chip, KpiTile, ToastBox, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { HelpdeskTicketDto, EmployeeRoleDto, SessionDto } from "../../types";

function SlaTicker({ deadlineStr }: { deadlineStr: string }) {
  const [secondsLeft, setSecondsLeft] = useState(0);

  useEffect(() => {
    const calculateTimeLeft = () => {
      const diff = new Date(deadlineStr).getTime() - Date.now();
      setSecondsLeft(Math.max(0, Math.floor(diff / 1000)));
    };
    calculateTimeLeft();
    const interval = setInterval(calculateTimeLeft, 1000);
    return () => clearInterval(interval);
  }, [deadlineStr]);

  if (secondsLeft <= 0) {
    return <span className="font-mono text-rose font-bold animate-pulse">⚠️ SLA VIOLATED</span>;
  }

  const hours = Math.floor(secondsLeft / 3600);
  const minutes = Math.floor((secondsLeft % 3600) / 60);
  const seconds = secondsLeft % 60;

  const pad = (n: number) => (n < 10 ? "0" : "") + n;

  return (
    <span className="font-mono text-cyan">
      ⏱ {pad(hours)}:{pad(minutes)}:{pad(seconds)}
    </span>
  );
}

export function IncidentSlaDashboard() {
  const [tickets, setTickets] = useState<HelpdeskTicketDto[]>([]);
  const [people, setPeople] = useState<EmployeeRoleDto[]>([]);
  const [session, setSession] = useState<SessionDto | null>(null);
  
  const [selectedOwner, setSelectedOwner] = useState<Record<string, string>>({});
  const [toast, setToast] = useState<Toast>(null);

  const loadData = async () => {
    try {
      const s = await transport.currentSession();
      setSession(s);

      const data = await transport.getAllIncidentTickets();
      setTickets(data);

      const pList = await transport.getEmployeesWithRoles();
      setPeople(pList);
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load incident tickets." });
    }
  };

  useEffect(() => {
    loadData();
  }, []);

  const handleStatusChange = async (ticketId: number, status: string) => {
    try {
      await transport.updateTicketStatus(ticketId, status);
      setToast({ kind: "ok", text: `Ticket #${ticketId} status updated to ${status}.` });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to update ticket status." });
    }
  };

  const handleReassign = async (ticketId: number) => {
    const ownerId = selectedOwner[ticketId];
    if (!ownerId) {
      setToast({ kind: "err", text: "Please select an owner to assign." });
      return;
    }

    try {
      await transport.assignTicketToOwner(ticketId, Number(ownerId));
      setToast({ kind: "ok", text: `Ticket #${ticketId} successfully assigned.` });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to assign ticket." });
    }
  };

  const handleOwnerChange = (ticketId: string, val: string) => {
    setSelectedOwner(prev => ({ ...prev, [ticketId]: val }));
  };

  const canUpdate = session?.permissions.includes("helpdesk:UPDATE");

  return (
    <div className="max-w-[1100px] space-y-6">
      <div>
        <h1 className="font-display text-xl font-bold text-ink">Incident SLA Dashboard</h1>
        <p className="text-xs text-dim mt-1">Audit active incident tickets, check live SLA counters, and manage ticket ownership.</p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="ACTIVE TICKETS" value={`${tickets.filter(t => t.status !== "Resolved" && t.status !== "Closed").length}`} tone="amber" />
        <KpiTile label="RESOLVED TODAY" value={`${tickets.filter(t => t.status === "Resolved").length}`} tone="mint" />
        <KpiTile label="TOTAL TICKETS IN QUEUE" value={`${tickets.length}`} tone="violet" />
      </div>

      <ToastBox toast={toast} />

      <GlassCard className="p-5 space-y-4">
        <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Active Incident Queue</h2>
        {tickets.length === 0 ? (
          <p className="text-xs text-faint">No incident tickets logged.</p>
        ) : (
          <div className="space-y-4">
            {tickets.map((t) => (
              <div key={t.id.toString()} className="border border-line bg-glass/20 p-4 rounded-xl space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-line/35 pb-2">
                  <div className="flex items-center gap-3">
                    <span className="font-mono text-xs text-ink font-semibold">Incident #{t.id.toString()}</span>
                    <span className="text-xs text-faint font-mono">[{t.category}]</span>
                    <Chip tone={t.status === "Open" ? "rose" : t.status === "InProgress" ? "amber" : t.status === "Resolved" ? "mint" : "dim"}>
                      {t.status}
                    </Chip>
                  </div>
                  <div className="text-xs font-semibold">
                    SLA: <SlaTicker deadlineStr={t.sla_deadline} />
                  </div>
                </div>

                <div className="text-xs text-dim space-y-1">
                  <div className="font-semibold text-ink">{t.title}</div>
                  <p className="text-faint italic leading-relaxed" data-pii>
                    {t.encrypted_payload}
                  </p>
                </div>

                <div className="flex flex-wrap items-center gap-4 pt-2 text-xs">
                  {canUpdate ? (
                    <>
                      <div className="flex items-center gap-1.5">
                        <span className="text-faint text-[10px] uppercase font-mono">Status:</span>
                        <select
                          value={t.status}
                          onChange={(e) => handleStatusChange(Number(t.id), e.target.value)}
                          className="rounded-lg border border-line bg-glass px-2.5 py-1 text-[11px] text-ink outline-none"
                        >
                          <option value="Open">Open</option>
                          <option value="InProgress">In Progress</option>
                          <option value="Resolved">Resolved</option>
                          <option value="Closed">Closed</option>
                        </select>
                      </div>

                      <div className="flex items-center gap-1.5 ml-auto">
                        <span className="text-faint text-[10px] uppercase font-mono">Reassign:</span>
                        <select
                          value={selectedOwner[t.id.toString()] || ""}
                          onChange={(e) => handleOwnerChange(t.id.toString(), e.target.value)}
                          className="rounded-lg border border-line bg-glass px-2.5 py-1 text-[11px] text-ink outline-none"
                        >
                          <option value="">-- Assign Owner --</option>
                          {people.map(p => (
                            <option key={p.employee_id.toString()} value={p.employee_id.toString()}>
                              {p.full_name} ({p.employee_code})
                            </option>
                          ))}
                        </select>
                        <button
                          onClick={() => handleReassign(Number(t.id))}
                          className="px-2.5 py-1 bg-cyan/15 text-cyan hover:bg-cyan/25 font-semibold rounded-lg text-[11px] transition-all"
                        >
                          Assign
                        </button>
                      </div>
                    </>
                  ) : (
                    <span className="text-[11px] text-faint">
                      🔒 Controls Gated (Requires helpdesk:UPDATE clearance)
                    </span>
                  )}
                </div>
              </div>
            ))}
          </div>
        )}
      </GlassCard>
    </div>
  );
}
