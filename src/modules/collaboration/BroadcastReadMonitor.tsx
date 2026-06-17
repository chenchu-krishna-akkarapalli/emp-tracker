import { useState, useEffect } from "react";
import { GlassCard, KpiTile, AuroraButton, ToastBox, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { BroadcastDto, SessionDto } from "../../types";

export function BroadcastReadMonitor() {
  const [broadcasts, setBroadcasts] = useState<BroadcastDto[]>([]);
  const [session, setSession] = useState<SessionDto | null>(null);
  const [readStats, setReadStats] = useState<Record<string, number>>({});
  
  const [newTitle, setNewTitle] = useState("");
  const [newContent, setNewContent] = useState("");
  const [toast, setToast] = useState<Toast>(null);

  const loadData = async () => {
    try {
      const s = await transport.currentSession();
      setSession(s);

      const list = await transport.getActiveBroadcasts();
      setBroadcasts(list);

      // Fetch read stats for each broadcast
      const stats: Record<string, number> = {};
      for (const b of list) {
        try {
          const count = await transport.getBroadcastReadStats(Number(b.id));
          stats[b.id.toString()] = count;
        } catch (e) {
          console.error(`Failed to fetch stats for broadcast #${b.id}`, e);
        }
      }
      setReadStats(stats);
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load broadcasts." });
    }
  };

  useEffect(() => {
    loadData();
  }, []);

  const handleMarkAsRead = async (broadcastId: number) => {
    try {
      await transport.markBroadcastAsRead(broadcastId);
      setToast({ kind: "ok", text: "Broadcast marked as read." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to mark as read." });
    }
  };

  const handlePublish = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newTitle || !newContent) {
      setToast({ kind: "err", text: "Please supply both title and content." });
      return;
    }

    try {
      await transport.publishBroadcast(newTitle, newContent);
      setNewTitle("");
      setNewContent("");
      setToast({ kind: "ok", text: "Corporate broadcast published successfully." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to publish broadcast." });
    }
  };

  const canPublish = session?.permissions.includes("collaboration:CREATE") || session?.permissions.includes("collaboration:UPDATE");

  return (
    <div className="max-w-[1100px] space-y-6">
      <div>
        <h1 className="font-display text-xl font-bold text-ink">Broadcast Read Monitor</h1>
        <p className="text-xs text-dim mt-1">Publish critical company alerts and track mandatory-read confirmation telemetry.</p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="ACTIVE BROADCASTS" value={`${broadcasts.length}`} tone="cyan" />
        <KpiTile label="TOTAL READ CONFIRMATIONS" value={`${Object.values(readStats).reduce((sum, v) => sum + v, 0)}`} tone="mint" />
        <KpiTile label="VERIFIED RECIPIENTS" value="All Staff" tone="violet" />
      </div>

      <ToastBox toast={toast} />

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        {/* Broadcast Feed */}
        <GlassCard className="p-5 lg:col-span-2 space-y-4">
          <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Announcements Feed</h2>
          {broadcasts.length === 0 ? (
            <p className="text-xs text-faint">No active broadcasts logged.</p>
          ) : (
            <div className="space-y-4">
              {broadcasts.map((b) => (
                <div key={b.id.toString()} className="border border-line bg-glass/10 p-4 rounded-xl space-y-3">
                  <div className="flex justify-between items-start border-b border-line/35 pb-2">
                    <div>
                      <h3 className="font-semibold text-xs text-ink">{b.title}</h3>
                      <span className="text-[10px] text-faint font-mono">By: {b.sender_name}</span>
                    </div>
                    <div className="text-[11px] font-mono text-cyan">
                      Confirmed Reads: {readStats[b.id.toString()] ?? 0}
                    </div>
                  </div>

                  <p className="text-xs text-dim leading-relaxed" data-pii>
                    {b.content}
                  </p>

                  <div className="flex justify-between items-center pt-2">
                    <span className="text-[10px] text-faint font-mono">
                      Published: {new Date(b.created_at).toLocaleString()}
                    </span>
                    <button
                      onClick={() => handleMarkAsRead(Number(b.id))}
                      className="px-2.5 py-1 text-[11px] font-semibold bg-mint/15 text-mint rounded-lg hover:bg-mint/25 transition-all"
                    >
                      Acknowledge & Mark Read
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </GlassCard>

        {/* Publish form */}
        <GlassCard className="p-5 space-y-4 h-fit">
          <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Publish Announcement</h2>
          {canPublish ? (
            <form onSubmit={handlePublish} className="space-y-4">
              <div>
                <label className="block text-[11px] font-mono text-faint mb-1.5">BROADCAST TITLE</label>
                <input
                  type="text"
                  placeholder="e.g. Critical System Upgrade Schedule"
                  value={newTitle}
                  onChange={(e) => setNewTitle(e.target.value)}
                  className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                />
              </div>

              <div>
                <label className="block text-[11px] font-mono text-faint mb-1.5">CONTENT BODY</label>
                <textarea
                  placeholder="Write message details..."
                  value={newContent}
                  onChange={(e) => setNewContent(e.target.value)}
                  rows={5}
                  className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60 resize-none"
                />
              </div>

              <AuroraButton type="submit" className="w-full py-2.5 text-xs">
                Publish Broadcast
              </AuroraButton>
            </form>
          ) : (
            <div className="text-xs text-faint py-8 text-center flex flex-col items-center justify-center gap-2">
              <span>🔒 Publishing Locked</span>
              <span className="text-[10px]">Requires collaboration:CREATE clearance.</span>
            </div>
          )}
        </GlassCard>
      </div>
    </div>
  );
}
