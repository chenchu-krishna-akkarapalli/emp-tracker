/**
 * HRLeaveApprovals — manager-facing leave approval dashboard (Bug bug-1 §4).
 *
 * Lists every leave request (the hub returns the org-wide set for approvers) inside
 * a tabbed Leave Ledger. Pending requests render live "Approve" / "Reject" buttons
 * bound to `transport.approveLeaveRequest` / `rejectLeaveRequest` (mapped to the
 * request's `leave_rq_id`). The G5/authz gate on the hub still enforces that only a
 * holder of `LeaveClearance::EXECUTE_APPROVALS` can action a request — this view is
 * additionally guarded client-side so non-managers see a locked panel, never the
 * controls.
 *
 * Real-time: subscribes to `leave_sync` (approve/reject elsewhere) AND polls so a
 * freshly submitted request surfaces in the Pending tab without a manual reload.
 * Fail-secure: a rejected hub transaction surfaces an error toast and re-queries so
 * the UI snaps back to the server's authoritative state (Rules §2).
 */
import { useCallback, useEffect, useState } from "react";
import { ToastBox, KpiTile, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { LeaveRequestDto } from "../../types";
import { LEAVE, ESS } from "../rbac/bits";
import { useAuth } from "../rbac/AuthProvider";
import { useLeaveSync } from "../../hooks/useLeaveSync";
import { LeaveLedger } from "./LeaveLedger";

export function HRLeaveApprovals() {
  const { session } = useAuth();
  const [requests, setRequests] = useState<LeaveRequestDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [toast, setToast] = useState<Toast>(null);

  const isManager = session
    ? (session.clearance & ESS.MANAGER_REVIEW) !== 0 ||
      (session.leave_clearance & LEAVE.EXECUTE_APPROVALS) !== 0
    : false;

  const load = useCallback(async () => {
    try {
      setRequests(await transport.getLeaveRequests());
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (!isManager) {
      setLoading(false);
      return;
    }
    void load();
    // Poll fallback so a newly submitted request appears in Pending even if the
    // live notification is missed (SSE reconnect gap).
    const t = setInterval(load, 20_000);
    return () => clearInterval(t);
  }, [isManager, load]);

  // Re-query the moment any leave status changes anywhere in the org.
  useLeaveSync({ onLeaveSync: () => void load() });

  const handleApprove = async (id: string) => {
    setBusyId(id);
    setToast(null);
    try {
      await transport.approveLeaveRequest(id);
      setToast({ kind: "ok", text: "Leave request approved." });
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setBusyId(null);
      await load(); // snap back to authoritative server state (fail-secure)
    }
  };

  const handleReject = async (id: string) => {
    setBusyId(id);
    setToast(null);
    try {
      await transport.rejectLeaveRequest(id);
      setToast({ kind: "ok", text: "Leave request rejected." });
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setBusyId(null);
      await load();
    }
  };

  if (!isManager) {
    return (
      <div className="glass rounded-2xl p-8 text-center space-y-2 max-w-[560px]">
        <div className="text-3xl">🔒</div>
        <div className="font-display text-[15px] font-semibold">Approvals restricted</div>
        <p className="text-[13px] text-dim">
          This console requires <span className="font-mono text-violet">LeaveClearance::EXECUTE_APPROVALS</span>.
          Your account can submit and track leave from the Leave module.
        </p>
      </div>
    );
  }

  if (loading && requests.length === 0) {
    return (
      <div className="glass rounded-2xl p-6 text-dim text-sm animate-pulse">
        Loading the approval ledger through the firewall…
      </div>
    );
  }

  const pending = requests.filter((r) => r.status === "PendingManager").length;
  const approved = requests.filter((r) => r.status === "Approved").length;
  const rejected = requests.filter((r) => r.status === "Rejected").length;

  return (
    <div className="max-w-[1000px] space-y-6">
      <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
        <KpiTile label="Awaiting Approval" value={String(pending)} tone="amber" />
        <KpiTile label="Approved" value={String(approved)} tone="mint" />
        <KpiTile label="Rejected" value={String(rejected)} tone="rose" />
      </div>

      <div className="flex items-center justify-between">
        <div className="font-display text-[16px] font-semibold flex items-center gap-2">
          Leave Approval Ledger
          {pending > 0 && (
            <span className="font-mono text-[11px] bg-amber/15 text-amber px-2 py-0.5 rounded-full animate-pulse">
              {pending} pending
            </span>
          )}
        </div>
        <ToastBox toast={toast} />
      </div>

      <LeaveLedger
        requests={requests}
        canApprove
        busyId={busyId}
        onApprove={handleApprove}
        onReject={handleReject}
      />
    </div>
  );
}
