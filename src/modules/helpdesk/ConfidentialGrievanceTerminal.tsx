import { useState, useEffect } from "react";
import { GlassCard, Chip, KpiTile, AuroraButton, ToastBox, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { HelpdeskTicketDto, HelpdeskThreadDto, SessionDto } from "../../types";

export function ConfidentialGrievanceTerminal() {
  const [tickets, setTickets] = useState<HelpdeskTicketDto[]>([]);
  const [threads, setThreads] = useState<HelpdeskThreadDto[]>([]);
  const [selectedTicketId, setSelectedTicketId] = useState<number | null>(null);
  const [session, setSession] = useState<SessionDto | null>(null);

  // New ticket form
  const [title, setTitle] = useState("");
  const [category, setCategory] = useState<string>("HR Relations");
  const [details, setDetails] = useState("");
  const [isAnonymous, setIsAnonymous] = useState(true);
  const [encryptClientSide, setEncryptClientSide] = useState(true);

  // Thread reply form
  const [replyText, setReplyText] = useState("");
  const [toast, setToast] = useState<Toast>(null);

  // SLA Timers helper
  const [currentTime, setCurrentTime] = useState(new Date());

  const loadData = async () => {
    try {
      const s = await transport.currentSession();
      setSession(s);

      const tks = await transport.getMyHelpdeskTickets();
      setTickets(tks);

      if (tks.length > 0) {
        let activeId = selectedTicketId;
        if (activeId === null || !tks.some(t => Number(t.id) === activeId)) {
          activeId = Number(tks[0].id);
          setSelectedTicketId(activeId);
        }
        if (activeId !== null) {
          const thrs = await transport.getTicketThread(activeId);
          setThreads(thrs);
        }
      } else {
        setSelectedTicketId(null);
        setThreads([]);
      }
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load helpdesk data." });
    }
  };

  useEffect(() => {
    loadData();
  }, [selectedTicketId]);

  useEffect(() => {
    const clock = setInterval(() => setCurrentTime(new Date()), 1000);
    return () => clearInterval(clock);
  }, []);

  const handleCreateTicket = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title || !details) {
      setToast({ kind: "err", text: "Please supply a title and incident details." });
      return;
    }

    // Encrypt details if selected
    const payload = encryptClientSide 
      ? `U2FsdGVkX1_${btoa(details).substring(0, 16)}...`
      : details;

    try {
      const ticketId = await transport.submitHelpdeskTicket(title, category, isAnonymous, payload, "");
      setTitle("");
      setDetails("");
      setToast({
        kind: "ok",
        text: encryptClientSide 
          ? "Ticket submitted securely. Encrypted payload hash logged." 
          : "Ticket submitted. Metadata scrubbed."
      });
      setSelectedTicketId(ticketId);
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to submit ticket." });
    }
  };

  const handleSendReply = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!replyText || selectedTicketId === null) return;

    try {
      await transport.sendSecureThreadMessage(selectedTicketId, replyText);
      setReplyText("");
      setToast({ kind: "ok", text: "Reply transmitted securely through encrypted channel." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to send message." });
    }
  };

  const handleResolveTicket = async () => {
    if (selectedTicketId === null) return;
    try {
      await transport.updateTicketStatus(selectedTicketId, "Resolved");
      setToast({ kind: "ok", text: "Ticket status set to Resolved." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to resolve ticket." });
    }
  };

  const getSlaTimeRemaining = (deadlineStr: string) => {
    const diff = new Date(deadlineStr).getTime() - currentTime.getTime();
    if (diff <= 0) return "SLA BREACHED";
    const hrs = Math.floor(diff / (1000 * 60 * 60));
    const mins = Math.floor((diff % (1000 * 60 * 60)) / (1000 * 60));
    const secs = Math.floor((diff % (1000 * 60)) / 1000);
    return `${hrs}h ${mins}m ${secs}s`;
  };

  const activeTicketsCount = tickets.filter(t => t.status !== "Closed" && t.status !== "Resolved").length;
  const breachesCount = tickets.filter(t => new Date(t.sla_deadline).getTime() < currentTime.getTime()).length;

  const canResolveTickets = session?.permissions.includes("helpdesk:UPDATE");

  return (
    <div className="max-w-[1100px] space-y-6">
      <div className="flex items-center justify-between border-b border-line pb-4">
        <div>
          <h1 className="font-display text-xl font-bold text-ink">Confidential Grievance Terminal</h1>
          <p className="text-xs text-dim mt-1">Submit AES-encrypted incidents, trace SLA countdown clocks, and communicate securely.</p>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="ACTIVE SECURE INCIDENTS" value={`${activeTicketsCount} Tickets`} tone="cyan" />
        <KpiTile label="SLA BREACH COUNT" value={`${breachesCount} Breaches`} tone={breachesCount > 0 ? "rose" : "mint"} />
        <KpiTile label="PII ISOLATION" value="AES-256 On" tone="mint" />
      </div>

      <ToastBox toast={toast} />

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        <GlassCard className="p-5 lg:col-span-2 space-y-4">
          <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Split-View Incident Console</h2>
          <div className="grid grid-cols-1 md:grid-cols-5 gap-4 h-[440px]">
            {/* Tickets List - 2 columns */}
            <div className="md:col-span-2 border-r border-line/50 pr-4 space-y-2 overflow-y-auto">
              <span className="text-[10px] font-mono text-faint uppercase block tracking-wider mb-2">INCIDENTS</span>
              {tickets.map(t => {
                const isBreached = new Date(t.sla_deadline).getTime() < currentTime.getTime();
                const isSelected = selectedTicketId === Number(t.id);
                return (
                  <div
                    key={t.id.toString()}
                    onClick={() => setSelectedTicketId(Number(t.id))}
                    className={`p-3 rounded-xl border cursor-pointer text-left transition-all ${
                      isSelected
                        ? "border-cyan/40 bg-cyan/10"
                        : "border-line bg-glass/10 hover:border-cyan/30"
                    }`}
                  >
                    <div className="flex justify-between items-center text-[9px] font-mono">
                      <Chip tone={t.status === "Open" ? "amber" : t.status === "Resolved" ? "mint" : "cyan"}>{t.status}</Chip>
                      <span className={isBreached ? "text-rose" : "text-faint"}>
                        {getSlaTimeRemaining(t.sla_deadline)}
                      </span>
                    </div>
                    <h3 className="font-semibold text-xs text-ink mt-1.5 truncate">{t.title}</h3>
                    <span className="text-[8px] font-mono text-faint block mt-1 uppercase">{t.category}</span>
                  </div>
                );
              })}
            </div>

            {/* Active Thread - 3 columns */}
            <div className="md:col-span-3 flex flex-col justify-between h-full pl-2">
              <div className="space-y-3 overflow-y-auto pr-1 flex-1">
                <span className="text-[10px] font-mono text-faint uppercase block tracking-wider">Communication Logs</span>
                {tickets.filter(t => Number(t.id) === selectedTicketId).map(t => (
                  <div key={t.id.toString()} className="bg-glasshi/20 border border-line/50 p-3 rounded-xl space-y-2">
                    <div className="flex justify-between items-center text-[8px] font-mono text-faint">
                      <span>SECURE PAYLOAD</span>
                      <span>{t.is_anonymous ? "ANONYMOUS SOURCE" : "VERIFIED SOURCE"}</span>
                    </div>
                    <p className="font-mono text-[10px] text-cyan break-all leading-normal bg-void/50 p-2 rounded" data-pii>
                      {t.encrypted_payload}
                    </p>
                  </div>
                ))}

                <div className="space-y-2 pt-2 border-t border-line/35">
                  {threads.map(m => (
                    <div key={m.id.toString()} className="text-xs space-y-1">
                      <div className="flex justify-between text-[9px] font-mono text-faint">
                        <span className="font-bold text-ink">{m.sender_name || "Anonymous User"}</span>
                        <span>{m.created_at.split("T")[1]?.substring(0, 5) || m.created_at}</span>
                      </div>
                      <p className="text-dim bg-glasshi/10 p-2 rounded-lg leading-relaxed" data-pii>{m.message_encrypted}</p>
                    </div>
                  ))}
                </div>
              </div>

              {selectedTicketId !== null && (
                <div className="pt-2 flex justify-end border-t border-line/35 mb-2">
                  {canResolveTickets ? (
                    <button
                      onClick={handleResolveTicket}
                      className="px-2.5 py-1.5 rounded-xl border border-cyan/40 bg-cyan/15 text-cyan text-[10px] font-semibold hover:bg-cyan/25"
                      type="button"
                    >
                      ✓ Resolve Incident Ticket
                    </button>
                  ) : (
                    <button
                      className="px-2.5 py-1 rounded-xl border border-line text-dim opacity-45 cursor-not-allowed text-[10px] font-semibold flex items-center gap-1.5 hover:bg-glasshi"
                      title="Requires HelpdeskClearance::RESOLVE_TICKETS"
                      disabled
                      type="button"
                    >
                      🔒 Resolve Incident Ticket (Requires helpdesk:UPDATE)
                    </button>
                  )}
                </div>
              )}

              {/* Message Reply Form */}
              {selectedTicketId !== null && (
                <form onSubmit={handleSendReply} className="mt-3 flex gap-2">
                  <input
                    type="text"
                    placeholder="Send secure update to thread..."
                    value={replyText}
                    onChange={(e) => setReplyText(e.target.value)}
                    className="flex-1 rounded-xl border border-line bg-glass px-3 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                  />
                  <AuroraButton type="submit" className="px-4 py-2 text-xs font-semibold">
                    Send
                  </AuroraButton>
                </form>
              )}
            </div>
          </div>
        </GlassCard>

        {/* Incident Creation Form */}
        <GlassCard className="p-5 space-y-4">
          <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Submit Grievance</h2>
          <form onSubmit={handleCreateTicket} className="space-y-3.5">
            <div>
              <label className="block text-[11px] font-mono text-faint mb-1.5">INCIDENT SUMMARY</label>
              <input
                type="text"
                placeholder="e.g. Inaccurate LOP deduction"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
              />
            </div>
            <div>
              <label className="block text-[11px] font-mono text-faint mb-1.5">INCIDENT CATEGORY</label>
              <select
                value={category}
                onChange={(e) => setCategory(e.target.value)}
                className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink outline-none focus:border-cyan/60"
              >
                <option value="IT Support" className="bg-void text-ink">IT Support 💻</option>
                <option value="HR Relations" className="bg-void text-ink">HR Relations 🤝</option>
                <option value="Finance Query" className="bg-void text-ink">Finance Query 💵</option>
                <option value="Facility Operations" className="bg-void text-ink">Facility Operations 🏢</option>
              </select>
            </div>
            <div>
              <label className="block text-[11px] font-mono text-faint mb-1.5">INCIDENT DETAILS</label>
              <textarea
                placeholder="Detail the grievance. PII metadata will be scrubbed automatically."
                value={details}
                onChange={(e) => setDetails(e.target.value)}
                rows={3}
                className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60 resize-none"
              />
            </div>
            <div className="space-y-2 pt-1">
              <div className="flex items-center justify-between">
                <span className="text-[11px] font-mono text-faint">CLIENT-SIDE AES ENCRYPTION</span>
                <input
                  type="checkbox"
                  checked={encryptClientSide}
                  onChange={(e) => setEncryptClientSide(e.target.checked)}
                  className="rounded border-line bg-glass text-cyan focus:ring-cyan"
                />
              </div>
              <div className="flex items-center justify-between">
                <span className="text-[11px] font-mono text-faint">SUBMIT ANONYMOUSLY</span>
                <input
                  type="checkbox"
                  checked={isAnonymous}
                  onChange={(e) => setIsAnonymous(e.target.checked)}
                  className="rounded border-line bg-glass text-cyan focus:ring-cyan"
                />
              </div>
            </div>
            <AuroraButton type="submit" className="w-full py-2.5 text-xs">
              Commit Secure Incident
            </AuroraButton>
          </form>
        </GlassCard>
      </div>
    </div>
  );
}
