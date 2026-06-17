import { useState, useEffect } from "react";
import { transport } from "../../lib/transport";
import { GlassCard, AuroraButton, GhostButton, Chip } from "../../components/ui";

interface LocalPunch {
  id: number;
  type: "in" | "out";
  time: string;
  sig: string;
}

export function OnlineSyncView() {
  const [offline, setOffline] = useState(false);
  const [queuedPunches, setQueuedPunches] = useState<LocalPunch[]>([]);
  const [syncedPunches, setSyncedPunches] = useState<LocalPunch[]>([]);
  const [emailLogs, setEmailLogs] = useState<any[]>([]);
  const [sseEvents, setSseEvents] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);

  const workstationId = localStorage.getItem("et.workstationId") ?? "WEB-DEFAULT";

  const fetchEmailLogs = async () => {
    try {
      const logs = await transport.getEmailLogs();
      setEmailLogs(logs);
    } catch {
      // Ignore if unauthorized or offline
    }
  };

  useEffect(() => {
    fetchEmailLogs();
    const interval = setInterval(fetchEmailLogs, 10000);
    return () => clearInterval(interval);
  }, []);

  // Listen to live SSE notifications in-app
  useEffect(() => {
    if (transport.surface === "web") {
      const token = sessionStorage.getItem("et.token");
      if (token) {
        const base = (import.meta.env.VITE_API_BASE_URL as string | undefined) ?? "/api";
        const es = new EventSource(`${base}/v1/notifications/stream`);
        es.onmessage = (ev) => {
          setSseEvents((prev) => [
            `[${new Date().toLocaleTimeString()}] RECEIVED SSE: ${ev.data}`,
            ...prev.slice(0, 19),
          ]);
        };
        es.addEventListener("payslip_released", (ev: any) => {
          setSseEvents((prev) => [
            `[${new Date().toLocaleTimeString()}] RELEASE EVENT: ${ev.data}`,
            ...prev.slice(0, 19),
          ]);
        });
        return () => es.close();
      }
    }
  }, []);

  const triggerLocalPunch = (type: "in" | "out") => {
    const nowStr = new Date().toISOString();
    const mockSig = `sig-sha256-${Math.random().toString(36).substring(2, 12)}`;
    
    if (offline) {
      // Queue offline
      setQueuedPunches((prev) => [
        ...prev,
        {
          id: Date.now(),
          type,
          time: nowStr,
          sig: mockSig,
        },
      ]);
      setSseEvents((prev) => [
        `[${new Date().toLocaleTimeString()}] OFFLINE QUEUE: Registered '${type}' punch locally.`,
        ...prev,
      ]);
    } else {
      // Direct sync
      setBusy(true);
      transport.punch(type)
        .then(() => {
          setSyncedPunches((prev) => [
            { id: Date.now(), type, time: nowStr, sig: mockSig },
            ...prev,
          ]);
          setSseEvents((prev) => [
            `[${new Date().toLocaleTimeString()}] SYNCED PUNCH: Successfully posted '${type}' punch to hub server.`,
            ...prev,
          ]);
        })
        .catch((e) => {
          setSseEvents((prev) => [
            `[${new Date().toLocaleTimeString()}] ERROR: Direct punch post failed: ${e}`,
            ...prev,
          ]);
        })
        .finally(() => setBusy(false));
    }
  };

  const syncQueue = async () => {
    if (queuedPunches.length === 0) return;
    setBusy(true);
    setSseEvents((prev) => [
      `[${new Date().toLocaleTimeString()}] START SYNC: Flushing ${queuedPunches.length} punches to server...`,
      ...prev,
    ]);

    try {
      const session = await transport.currentSession();
      if (!session) throw new Error("No active session");

      const base = (import.meta.env.VITE_API_BASE_URL as string | undefined) ?? "/api";
      const res = await fetch(`${base}/v1/sync/punch`, {
        method: "POST",
        headers: {
          "content-type": "application/json",
          "x-workstation-id": workstationId,
        },
        body: JSON.stringify({
          events: queuedPunches.map((q) => ({
            employee_id: session.employee_id,
            event_type: q.type,
            occurred_at: q.time,
            verified_offline: true,
            device_sig: q.sig,
          })),
        }),
      });

      if (!res.ok) throw new Error(`Server returned ${res.status}`);

      setSyncedPunches((prev) => [...queuedPunches, ...prev]);
      setQueuedPunches([]);
      setSseEvents((prev) => [
        `[${new Date().toLocaleTimeString()}] SYNC COMPLETE: Queue flushed and verified on PostgreSQL hub ledger.`,
        ...prev,
      ]);
    } catch (e) {
      setSseEvents((prev) => [
        `[${new Date().toLocaleTimeString()}] SYNC FAILED: ${e}`,
        ...prev,
      ]);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-5 max-w-[900px]">
      <div className="grid md:grid-cols-3 gap-4">
        <GlassCard className="p-4 flex items-center justify-between">
          <div>
            <div className="text-[11px] font-mono tracking-wider text-faint">WORKSTATION BINDING</div>
            <div className="font-mono text-[14px] font-semibold text-cyan mt-1 truncate max-w-[160px]">
              {workstationId}
            </div>
          </div>
          <Chip tone="cyan">G1 BIND</Chip>
        </GlassCard>

        <GlassCard className="p-4 flex items-center justify-between">
          <div>
            <div className="text-[11px] font-mono tracking-wider text-faint">HUB CONTEXT</div>
            <div className="font-mono text-[14px] font-semibold text-mint mt-1">
              {offline ? "OFFLINE (SIM)" : "CONNECTED (LIVE)"}
            </div>
          </div>
          <span
            className={`w-3.5 h-3.5 rounded-full ${
              offline ? "bg-rose animate-pulse" : "bg-mint pulse-dot"
            }`}
          />
        </GlassCard>

        <GlassCard className="p-4 flex items-center justify-between">
          <div>
            <div className="text-[11px] font-mono tracking-wider text-faint">LOCAL QUEUE SIZE</div>
            <div className="font-mono text-[18px] font-bold text-violet mt-1">
              {queuedPunches.length} pending
            </div>
          </div>
          {queuedPunches.length > 0 && (
            <AuroraButton onClick={syncQueue} disabled={busy || offline} className="px-3.5 py-1 text-[11px]">
              Sync Now
            </AuroraButton>
          )}
        </GlassCard>
      </div>

      <div className="grid md:grid-cols-2 gap-4">
        {/* Sync Simulator */}
        <GlassCard className="p-5 space-y-4">
          <div className="flex justify-between items-center">
            <span className="font-display text-[15px] font-semibold">Offline-First Sync Simulator</span>
            <button
              onClick={() => setOffline(!offline)}
              className={`px-3 py-1 rounded-lg text-[12px] font-mono transition-colors border ${
                offline
                  ? "border-rose/40 bg-rose/10 text-rose"
                  : "border-mint/40 bg-mint/10 text-mint"
              }`}
            >
              {offline ? "🔌 Simulator: Offline" : "🌐 Simulator: Online"}
            </button>
          </div>

          <div className="space-y-4">
            <div className="flex gap-2">
              <GhostButton
                disabled={busy}
                onClick={() => triggerLocalPunch("in")}
                className="flex-1 py-3 text-[13px] font-semibold"
              >
                Punch In (Clock-In)
              </GhostButton>
              <GhostButton
                disabled={busy}
                onClick={() => triggerLocalPunch("out")}
                className="flex-1 py-3 text-[13px] font-semibold"
              >
                Punch Out (Clock-Out)
              </GhostButton>
            </div>

            {/* Local Queue list */}
            {queuedPunches.length > 0 && (
              <div className="space-y-2">
                <span className="text-[11px] font-mono text-faint block">LOCAL SQLITE PUNCH QUEUE</span>
                <div className="space-y-1.5 max-h-36 overflow-y-auto">
                  {queuedPunches.map((q) => (
                    <div
                      key={q.id}
                      className="flex justify-between items-center p-2 rounded-lg bg-white/5 border border-line text-[11px]"
                    >
                      <span className="font-semibold text-cyan uppercase">{q.type}</span>
                      <span className="text-dim">{new Date(q.time).toLocaleTimeString()}</span>
                      <span className="font-mono text-faint text-[9px] truncate max-w-[100px]">{q.sig}</span>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {/* Synced ledger list */}
            {syncedPunches.length > 0 && (
              <div className="space-y-2">
                <span className="text-[11px] font-mono text-mint block">SUCCESSFULLY SYNCED HUB LEDGER</span>
                <div className="space-y-1.5 max-h-36 overflow-y-auto">
                  {syncedPunches.map((s) => (
                    <div
                      key={s.id}
                      className="flex justify-between items-center p-2 rounded-lg bg-mint/5 border border-mint/20 text-[11px]"
                    >
                      <span className="font-semibold text-mint uppercase">✓ {s.type}</span>
                      <span className="text-dim">{new Date(s.time).toLocaleTimeString()}</span>
                      <span className="font-mono text-faint text-[9px] truncate max-w-[100px]">{s.sig}</span>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        </GlassCard>

        {/* Live SSE Streams */}
        <GlassCard className="p-5 space-y-4">
          <div className="flex justify-between items-center">
            <span className="font-display text-[15px] font-semibold">Live Event Stream (SSE Broadcast)</span>
            <span className="text-[10px] font-mono text-faint">PUBSUB HUB</span>
          </div>

          <div className="bg-black/40 border border-line rounded-xl p-4 font-mono text-[11px] text-faint h-[260px] overflow-y-auto space-y-2 select-text">
            {sseEvents.length === 0 ? (
              <div className="text-center text-dim py-10">
                Listening to SSE `/api/v1/notifications/stream`...
                <br />
                <span className="text-[10px] text-faint">Events will appear here in real time</span>
              </div>
            ) : (
              sseEvents.map((evt, i) => (
                <div key={i} className="border-b border-white/5 pb-1.5 last:border-0 last:pb-0 break-all text-ink">
                  {evt}
                </div>
              ))
            )}
          </div>
        </GlassCard>
      </div>

      {/* SMTP Email logs */}
      <GlassCard className="p-5 space-y-3">
        <div className="flex justify-between items-center">
          <div>
            <span className="font-display text-[15px] font-semibold block">SMTP Email Dispatch Logs</span>
            <span className="text-[11.5px] text-faint">
              Audit logs for transactional payslip emails sent to employees
            </span>
          </div>
          <GhostButton onClick={fetchEmailLogs} className="px-3 py-1 text-[11px]">
            Refresh Logs
          </GhostButton>
        </div>

        <div className="overflow-x-auto">
          <table className="w-full text-[12px]">
            <thead>
              <tr className="text-faint text-left border-b border-line">
                <th className="pb-2 pr-4">Recipient Email</th>
                <th className="pb-2 pr-4">Subject</th>
                <th className="pb-2 pr-4">Status</th>
                <th className="pb-2 pr-4">Sent At</th>
                <th className="pb-2">Details</th>
              </tr>
            </thead>
            <tbody>
              {emailLogs.length === 0 ? (
                <tr>
                  <td colSpan={5} className="text-center py-6 text-dim text-[13px]">
                    No email dispatches recorded in `email_log` table.
                  </td>
                </tr>
              ) : (
                emailLogs.map((log) => (
                  <tr key={log.id} className="border-b border-line/30 last:border-0">
                    <td className="py-2 pr-4 font-mono text-dim">{log.recipient_email}</td>
                    <td className="py-2 pr-4 truncate max-w-[200px]">{log.subject}</td>
                    <td className="py-2 pr-4">
                      <Chip tone={log.status === "sent" ? "mint" : log.status === "failed" ? "rose" : "amber"}>
                        {log.status}
                      </Chip>
                    </td>
                    <td className="py-2 pr-4 font-mono text-faint">
                      {log.sent_at ? new Date(log.sent_at).toLocaleTimeString() : "—"}
                    </td>
                    <td className="py-2 font-mono text-[11px] text-rose-300 max-w-[150px] truncate" title={log.error_msg}>
                      {log.error_msg || "None"}
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </GlassCard>
    </div>
  );
}
