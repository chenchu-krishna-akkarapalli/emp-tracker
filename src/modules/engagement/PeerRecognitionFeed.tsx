import { useState, useEffect } from "react";
import { GlassCard, Chip, KpiTile, AuroraButton, ToastBox, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { PeerRecognitionDto, EmployeeRoleDto, SessionDto } from "../../types";

export function PeerRecognitionFeed() {
  const [feed, setFeed] = useState<PeerRecognitionDto[]>([]);
  const [people, setPeople] = useState<EmployeeRoleDto[]>([]);
  const [session, setSession] = useState<SessionDto | null>(null);
  
  const [recipientCode, setRecipientCode] = useState("");
  const [badgeType, setBadgeType] = useState("Star Performer");
  const [message, setMessage] = useState("");
  const [toast, setToast] = useState<Toast>(null);

  const loadData = async () => {
    try {
      const s = await transport.currentSession();
      setSession(s);

      const items = await transport.getRecognitionFeed();
      setFeed(items);

      const pList = await transport.getEmployeesWithRoles();
      setPeople(pList);
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load recognition feed." });
    }
  };

  useEffect(() => {
    loadData();
  }, []);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!recipientCode || !message) {
      setToast({ kind: "err", text: "Please select a coworker and add a message." });
      return;
    }

    try {
      await transport.publishPeerRecognition(recipientCode, badgeType, message);
      setRecipientCode("");
      setMessage("");
      setToast({ kind: "ok", text: "Kudos published to organization feed!" });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to publish kudos." });
    }
  };

  const getSenderName = (senderId: bigint) => {
    const p = people.find(x => x.employee_id === senderId);
    return p ? p.full_name : `Employee ID: ${senderId}`;
  };

  const getRecipientName = (recipientId: bigint) => {
    const p = people.find(x => x.employee_id === recipientId);
    return p ? p.full_name : `Employee ID: ${recipientId}`;
  };

  const canPublish = session?.permissions.includes("engagement:CREATE");

  return (
    <div className="max-w-[1100px] space-y-6">
      <div>
        <h1 className="font-display text-xl font-bold text-ink">Peer Recognition Feed</h1>
        <p className="text-xs text-dim mt-1">Celebrate team achievements and express public appreciation with organization-wide badges.</p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="PUBLIC KUDOS EXCHANGED" value={`${feed.length}`} tone="cyan" />
        <KpiTile label="MY RECEIVED BADGES" value={`${feed.filter(f => f.recipient_id === session?.employee_id).length}`} tone="mint" />
        <KpiTile label="AVAILABLE BADGES" value="5 Types" tone="violet" />
      </div>

      <ToastBox toast={toast} />

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        {/* Feed list */}
        <GlassCard className="p-5 lg:col-span-2 space-y-4">
          <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Kudos Feed</h2>
          {feed.length === 0 ? (
            <p className="text-xs text-faint">No achievements published yet. Be the first to recognize a peer!</p>
          ) : (
            <div className="space-y-4">
              {feed.map((f) => (
                <div key={f.id.toString()} className="border border-line bg-glass/10 p-4 rounded-xl space-y-2.5">
                  <div className="flex justify-between items-center text-xs">
                    <div className="flex items-center gap-1.5">
                      <span className="font-semibold text-ink">{getSenderName(f.sender_id)}</span>
                      <span className="text-faint">➔</span>
                      <span className="font-semibold text-cyan">{getRecipientName(f.recipient_id)}</span>
                    </div>
                    <Chip tone="violet">{f.badge_type}</Chip>
                  </div>
                  <p className="text-xs text-dim leading-relaxed italic">
                    "{f.message}"
                  </p>
                  <div className="text-[10px] text-faint font-mono">
                    Logged: {new Date(f.created_at).toLocaleString()}
                  </div>
                </div>
              ))}
            </div>
          )}
        </GlassCard>

        {/* Publish Kudos */}
        <GlassCard className="p-5 space-y-4 h-fit">
          <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Recognize Coworker</h2>
          {canPublish ? (
            <form onSubmit={handleSubmit} className="space-y-4">
              <div>
                <label className="block text-[11px] font-mono text-faint mb-1.5">RECIPIENT</label>
                <select
                  value={recipientCode}
                  onChange={(e) => setRecipientCode(e.target.value)}
                  className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                >
                  <option value="">-- Choose Coworker --</option>
                  {people
                    .filter(p => p.employee_id !== session?.employee_id)
                    .map(p => (
                      <option key={p.employee_id.toString()} value={p.employee_code}>
                        {p.full_name} ({p.employee_code})
                      </option>
                    ))}
                </select>
              </div>

              <div>
                <label className="block text-[11px] font-mono text-faint mb-1.5">BADGE TYPE</label>
                <select
                  value={badgeType}
                  onChange={(e) => setBadgeType(e.target.value)}
                  className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                >
                  <option value="Star Performer">⭐ Star Performer</option>
                  <option value="Team Player">🤝 Team Player</option>
                  <option value="Innovation Guru">💡 Innovation Guru</option>
                  <option value="Problem Solver">🛠 Problem Solver</option>
                  <option value="Customer Champion">❤️ Customer Champion</option>
                </select>
              </div>

              <div>
                <label className="block text-[11px] font-mono text-faint mb-1.5">APPRECIATION MESSAGE</label>
                <textarea
                  placeholder="Tell the team why they deserve this recognition..."
                  value={message}
                  onChange={(e) => setMessage(e.target.value)}
                  rows={4}
                  className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60 resize-none"
                />
              </div>

              <AuroraButton type="submit" className="w-full py-2.5 text-xs">
                Publish Kudos
              </AuroraButton>
            </form>
          ) : (
            <div className="text-xs text-faint py-8 text-center flex flex-col items-center justify-center gap-2">
              <span>🔒 Actions Locked</span>
              <span className="text-[10px]">Requires engagement:CREATE clearance.</span>
            </div>
          )}
        </GlassCard>
      </div>
    </div>
  );
}
