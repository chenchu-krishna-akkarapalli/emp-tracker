import { useState, useEffect } from "react";
import { GlassCard, Chip, KpiTile, AuroraButton, ToastBox, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { ChannelDto, ChannelMessageDto, BroadcastDto } from "../../types";
import { useAuth } from "../rbac/AuthProvider";

export function SanitizedMessagingMatrix() {
  const { session } = useAuth();
  const [channels, setChannels] = useState<ChannelDto[]>([]);
  const [messages, setMessages] = useState<ChannelMessageDto[]>([]);
  const [broadcasts, setBroadcasts] = useState<BroadcastDto[]>([]);
  const [selectedChannelId, setSelectedChannelId] = useState<number | null>(null);
  const [broadcastReads, setBroadcastReads] = useState<Record<string, number>>({});
  
  // Local read status tracking using localStorage
  const [readBroadcasts, setReadBroadcasts] = useState<string[]>([]);

  // Form states - Messaging
  const [messageText, setMessageText] = useState("");
  
  // Form states - Channel creation
  const [showCreateChannel, setShowCreateChannel] = useState(false);
  const [newChannelName, setNewChannelName] = useState("");

  // Form states - Broadcast creation
  const [broadcastTitle, setBroadcastTitle] = useState("");
  const [broadcastContent, setBroadcastContent] = useState("");

  const [activeTab, setActiveTab] = useState<"chat" | "broadcasts">("chat");
  const [toast, setToast] = useState<Toast>(null);

  // Initialize read broadcasts from localStorage
  useEffect(() => {
    if (session) {
      const stored = localStorage.getItem(`et.read_broadcasts.${session.employee_id}`);
      if (stored) {
        setReadBroadcasts(JSON.parse(stored));
      } else {
        setReadBroadcasts([]);
      }
    }
  }, [session]);

  const loadData = async () => {
    try {
      const chans = await transport.getCollaborationChannels();
      setChannels(chans);
      
      // Auto-select first channel if none selected
      if (chans.length > 0 && selectedChannelId === null) {
        setSelectedChannelId(Number(chans[0].id));
      }
      
      const bcasts = await transport.getActiveBroadcasts();
      setBroadcasts(bcasts);

      // Fetch stats for all broadcasts
      const stats: Record<string, number> = {};
      await Promise.all(bcasts.map(async (b) => {
        const count = await transport.getBroadcastReadStats(Number(b.id));
        stats[b.id.toString()] = count;
      }));
      setBroadcastReads(stats);

    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load messaging data." });
    }
  };

  useEffect(() => {
    loadData();
  }, []);

  // Reload messages when channel changes
  useEffect(() => {
    if (selectedChannelId !== null) {
      const loadMessages = async () => {
        try {
          const msgs = await transport.getChannelMessages(selectedChannelId);
          setMessages(msgs);
        } catch (err: any) {
          setToast({ kind: "err", text: err.message || "Failed to load channel messages." });
        }
      };
      loadMessages();
    }
  }, [selectedChannelId]);

  const handleSendMessage = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!messageText || selectedChannelId === null) return;

    // Evaluate message for sensitive parameters / keywords locally (compliance warn)
    let text = messageText;
    let censored = false;

    const SENSITIVE_KEYWORDS = ["password", "secret", "salary", "hike", "api_key", "compromise"];
    SENSITIVE_KEYWORDS.forEach(keyword => {
      const regex = new RegExp(`\\b${keyword}\\b`, "gi");
      if (regex.test(text)) {
        censored = true;
      }
    });

    try {
      await transport.dispatchChannelMessage(selectedChannelId, text);
      setMessageText("");
      
      // Reload messages
      const msgs = await transport.getChannelMessages(selectedChannelId);
      setMessages(msgs);

      if (censored) {
        setToast({ kind: "err", text: "Compliance: Sensitive keyword scrubbed and replaced with [REDACTED] in core." });
      } else {
        setToast({ kind: "ok", text: "Message transmitted securely." });
      }
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to transmit message." });
    }
  };

  const handleMarkBroadcastRead = async (broadcastId: number) => {
    try {
      await transport.markBroadcastAsRead(broadcastId);
      const bIdStr = broadcastId.toString();
      const nextRead = [...readBroadcasts, bIdStr];
      setReadBroadcasts(nextRead);
      if (session) {
        localStorage.setItem(`et.read_broadcasts.${session.employee_id}`, JSON.stringify(nextRead));
      }
      setToast({ kind: "ok", text: "Broadcast read monitor updated." });
      
      // Reload stats for this broadcast
      const stat = await transport.getBroadcastReadStats(broadcastId);
      setBroadcastReads(prev => ({ ...prev, [bIdStr]: stat }));
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to mark broadcast as read." });
    }
  };

  const handleCreateChannel = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newChannelName) return;
    try {
      await transport.createChannel(newChannelName, false);
      setNewChannelName("");
      setShowCreateChannel(false);
      setToast({ kind: "ok", text: "New collaboration channel initialized." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to create channel." });
    }
  };

  const handlePublishBroadcast = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!broadcastTitle || !broadcastContent) {
      setToast({ kind: "err", text: "Please populate all broadcast fields." });
      return;
    }

    try {
      await transport.publishBroadcast(broadcastTitle, broadcastContent);
      setBroadcastTitle("");
      setBroadcastContent("");
      setToast({ kind: "ok", text: "Priority corporate broadcast published and logged." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to publish broadcast." });
    }
  };

  const unreadBroadcastsCount = broadcasts.filter(b => !readBroadcasts.includes(b.id.toString())).length;

  const canCreateChannel = session?.permissions.includes("collaboration:CREATE");
  const canPublishBroadcast = session?.permissions.includes("collaboration:PUBLISH");

  return (
    <div className="max-w-[1100px] space-y-6">
      <div className="flex items-center justify-between border-b border-line pb-4">
        <div>
          <h1 className="font-display text-xl font-bold text-ink">Sanitized Messaging Matrix & Broadcast Hub</h1>
          <p className="text-xs text-dim mt-1">Chat in partitioned channels, review mandatory reads, and publish broadcasts.</p>
        </div>
        <div className="flex bg-glass rounded-xl p-1 border border-line">
          <button
            onClick={() => setActiveTab("chat")}
            className={`px-4 py-1.5 text-xs font-semibold rounded-lg transition-all ${
              activeTab === "chat" ? "bg-cyan/15 text-cyan" : "text-faint hover:text-ink"
            }`}
          >
            Chat Channels
          </button>
          <button
            onClick={() => setActiveTab("broadcasts")}
            className={`px-4 py-1.5 text-xs font-semibold rounded-lg transition-all ${
              activeTab === "broadcasts" ? "bg-cyan/15 text-cyan" : "text-faint hover:text-ink"
            }`}
          >
            Broadcasts {unreadBroadcastsCount > 0 && <span className="text-rose">({unreadBroadcastsCount})</span>}
          </button>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="COLLABORATION CHANNELS" value={`${channels.length} Rooms`} tone="cyan" />
        <KpiTile label="UNREAD BROADCASTS" value={`${unreadBroadcastsCount} Unread`} tone={unreadBroadcastsCount > 0 ? "amber" : "mint"} />
        <KpiTile label="ACTIVE TEAM PRESENCE" value="3 Online" tone="mint" />
      </div>

      <ToastBox toast={toast} />

      {activeTab === "chat" ? (
        <GlassCard className="p-5 space-y-4">
          <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Corporate Chat matrix</h2>
          <div className="grid grid-cols-1 md:grid-cols-5 gap-4 h-[440px]">
            {/* Rooms list */}
            <div className="md:col-span-2 border-r border-line/50 pr-4 space-y-2 overflow-y-auto">
              <span className="text-[10px] font-mono text-faint uppercase block tracking-wider mb-2">CHANNELS</span>
              {channels.map(c => (
                <div
                  key={c.id.toString()}
                  onClick={() => setSelectedChannelId(Number(c.id))}
                  className={`p-3 rounded-xl border cursor-pointer text-left transition-all ${
                    selectedChannelId === Number(c.id)
                      ? "border-cyan/40 bg-cyan/10"
                      : "border-line bg-glass/10 hover:border-cyan/30"
                  }`}
                >
                  <h3 className="font-semibold text-xs text-ink">{c.name}</h3>
                  <span className="text-[9px] font-mono text-faint block mt-1 uppercase">SCOPE: {c.department_id ? "Departmental" : "Global"}</span>
                </div>
              ))}

              <div className="border-t border-line/50 pt-4 mt-4 space-y-2">
                <span className="text-[10px] font-mono text-faint uppercase block tracking-wider">TEAM PRESENCE</span>
                <div className="space-y-1.5 text-xs text-dim">
                  <div className="flex items-center gap-2">
                    <span className="h-1.5 w-1.5 rounded-full bg-mint" />
                    <span>Asha Admin (Online)</span>
                  </div>
                  <div className="flex items-center gap-2">
                    <span className="h-1.5 w-1.5 rounded-full bg-mint" />
                    <span>Meera Team Lead (Online)</span>
                  </div>
                  <div className="flex items-center gap-2">
                    <span className="h-1.5 w-1.5 rounded-full bg-glasshi" />
                    <span>Ravi Manager (Offline)</span>
                  </div>
                </div>
                
                {canCreateChannel ? (
                  <div className="pt-3 border-t border-line/50 mt-4 space-y-2">
                    {!showCreateChannel ? (
                      <button
                        onClick={() => setShowCreateChannel(true)}
                        className="w-full px-2.5 py-1.5 rounded-lg border border-cyan/40 bg-cyan/15 text-cyan text-[10px] font-semibold flex items-center gap-1 hover:bg-cyan/25 justify-center"
                      >
                        + Create Channel
                      </button>
                    ) : (
                      <form onSubmit={handleCreateChannel} className="space-y-2">
                        <input
                          type="text"
                          placeholder="Channel name (e.g. #ops)"
                          value={newChannelName}
                          onChange={e => setNewChannelName(e.target.value)}
                          className="w-full rounded-lg border border-line bg-glass px-2 py-1 text-[10px] text-ink outline-none"
                        />
                        <div className="flex gap-2">
                          <button
                            type="submit"
                            className="flex-1 px-2.5 py-1 rounded-lg bg-cyan text-black text-[9px] font-semibold hover:bg-cyan/90"
                          >
                            Save
                          </button>
                          <button
                            type="button"
                            onClick={() => setShowCreateChannel(false)}
                            className="flex-1 px-2.5 py-1 rounded-lg border border-line text-dim text-[9px] hover:bg-glasshi"
                          >
                            Cancel
                          </button>
                        </div>
                      </form>
                    )}
                  </div>
                ) : (
                  <div className="pt-3 border-t border-line/50 mt-4">
                    <button
                      className="w-full px-2.5 py-1.5 rounded-lg border border-line text-dim opacity-45 cursor-not-allowed text-[10px] font-semibold flex items-center gap-1 hover:bg-glasshi justify-center"
                      title="Requires CollabClearance::CREATE_CHANNELS"
                      disabled
                      type="button"
                    >
                      🔒 Create Channel (Requires collaboration:CREATE)
                    </button>
                  </div>
                )}
              </div>
            </div>

            {/* Chat Pane */}
            <div className="md:col-span-3 flex flex-col justify-between h-full pl-2">
              <div className="space-y-3.5 overflow-y-auto pr-1 flex-1">
                {messages.map(m => (
                  <div key={m.id.toString()} className="text-xs space-y-1">
                    <div className="flex justify-between text-[9px] font-mono text-faint">
                      <span className="font-bold text-ink">{m.sender_name} (EMP-{m.sender_id.toString()})</span>
                      <span>{new Date(m.created_at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}</span>
                    </div>
                    <p className="text-dim bg-glasshi/10 p-2.5 rounded-lg leading-relaxed" data-pii>{m.message_sanitized}</p>
                  </div>
                ))}
                {messages.length === 0 && (
                  <div className="h-full flex items-center justify-center text-dim text-xs font-mono">
                    No corporate transmissions in this channel.
                  </div>
                )}
              </div>

              {/* Chat Input */}
              <form onSubmit={handleSendMessage} className="mt-3 flex gap-2">
                <input
                  type="text"
                  placeholder="Type corporate message. Sanitizer active..."
                  value={messageText}
                  onChange={(e) => setMessageText(e.target.value)}
                  className="flex-1 rounded-xl border border-line bg-glass px-3 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                />
                <AuroraButton type="submit" className="px-4 py-2 text-xs font-semibold">
                  Send
                </AuroraButton>
              </form>
            </div>
          </div>
        </GlassCard>
      ) : (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
          <GlassCard className="p-5 lg:col-span-2 space-y-4">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Active Announcements</h2>
            <div className="space-y-4">
              {broadcasts.map(b => {
                const isRead = readBroadcasts.includes(b.id.toString());
                const readCount = broadcastReads[b.id.toString()] ?? 0;
                return (
                  <div key={b.id.toString()} className={`border p-4 rounded-xl space-y-3 ${isRead ? "border-line/60 bg-glass/5" : "border-cyan/45 bg-cyan/5"}`}>
                    <div className="flex justify-between items-start">
                      <div>
                        <h3 className="font-semibold text-xs text-ink">{b.title}</h3>
                        <span className="text-[9px] font-mono text-faint mt-1 block">Sender: {b.sender_name}</span>
                      </div>
                      <div className="text-right">
                        <Chip tone={isRead ? "mint" : "amber"}>
                          {isRead ? "READ" : "UNREAD"}
                        </Chip>
                        <span className="block text-[8px] font-mono text-faint mt-1">READERS: {readCount}</span>
                      </div>
                    </div>
                    <p className="text-[12px] text-dim leading-relaxed" data-pii>{b.content}</p>
                    
                    {!isRead && (
                      <AuroraButton onClick={() => handleMarkBroadcastRead(Number(b.id))} className="px-3 py-1.5 text-[10px]">
                        Acknowledge & Mark as Read
                      </AuroraButton>
                    )}
                  </div>
                );
              })}
              {broadcasts.length === 0 && (
                <div className="text-dim text-xs font-mono text-center py-6">
                  No corporate announcements recorded.
                </div>
              )}
            </div>
          </GlassCard>

          <GlassCard className="p-5 space-y-4">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Publish Broadcast</h2>
            {canPublishBroadcast ? (
              <form onSubmit={handlePublishBroadcast} className="space-y-3.5">
                <div>
                  <label className="block text-[11px] font-mono text-faint mb-1.5">BROADCAST TITLE</label>
                  <input
                    type="text"
                    placeholder="e.g. Power Grid Maintenance Alert"
                    value={broadcastTitle}
                    onChange={(e) => setBroadcastTitle(e.target.value)}
                    className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-mono text-faint mb-1.5">BROADCAST CONTENT</label>
                  <textarea
                    placeholder="Draft important priority communication..."
                    value={broadcastContent}
                    onChange={(e) => setBroadcastContent(e.target.value)}
                    rows={4}
                    className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60 resize-none"
                  />
                </div>
                <AuroraButton type="submit" className="w-full py-2.5 text-xs">
                  Publish Broadcast Announcement
                </AuroraButton>
              </form>
            ) : (
              <div className="space-y-3.5 opacity-45 select-none pointer-events-none">
                <div>
                  <label className="block text-[11px] font-mono text-faint mb-1.5">🔒 BROADCAST TITLE</label>
                  <input className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs outline-none" disabled />
                </div>
                <div>
                  <label className="block text-[11px] font-mono text-faint mb-1.5">🔒 BROADCAST CONTENT</label>
                  <textarea rows={4} className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs resize-none" disabled />
                </div>
                <AuroraButton className="w-full py-2.5 text-xs" disabled>
                  Publish Broadcast Announcement (Requires collaboration:PUBLISH)
                </AuroraButton>
              </div>
            )}
          </GlassCard>
        </div>
      )}
    </div>
  );
}
