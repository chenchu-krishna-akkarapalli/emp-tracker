import { useState, useEffect } from "react";
import { GlassCard, Chip, KpiTile, ToastBox, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { ExpenseClaimDto, SessionDto } from "../../types";

export function ReceiptVerificationVault() {
  const [claims, setClaims] = useState<ExpenseClaimDto[]>([]);
  const [session, setSession] = useState<SessionDto | null>(null);
  const [verificationResults, setVerificationResults] = useState<Record<string, boolean>>({});
  const [verifyingHash, setVerifyingHash] = useState<Record<string, boolean>>({});
  const [toast, setToast] = useState<Toast>(null);

  const loadData = async () => {
    try {
      const s = await transport.currentSession();
      setSession(s);

      const data = await transport.getExpenseClaims();
      setClaims(data);
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load expense claims." });
    }
  };

  useEffect(() => {
    loadData();
  }, []);

  const handleVerifyReceipt = async (receiptHash: string) => {
    if (!receiptHash) return;
    setVerifyingHash(prev => ({ ...prev, [receiptHash]: true }));
    try {
      const isValid = await transport.verifyReceiptHash(receiptHash);
      setVerificationResults(prev => ({ ...prev, [receiptHash]: isValid }));
      setToast({
        kind: isValid ? "ok" : "err",
        text: isValid ? "Receipt hash is matching and verified in the tamper ledger." : "Receipt hash verification failed!"
      });
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to verify receipt hash." });
    } finally {
      setVerifyingHash(prev => ({ ...prev, [receiptHash]: false }));
    }
  };

  const handleReimburse = async (claimId: number) => {
    try {
      await transport.processReimbursement(claimId);
      setToast({ kind: "ok", text: "Reimbursement processed and logged successfully." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to process reimbursement." });
    }
  };

  const canApprove = session?.permissions.includes("expense:APPROVE");

  return (
    <div className="max-w-[1100px] space-y-6">
      <div>
        <h1 className="font-display text-xl font-bold text-ink">Receipt Verification Vault</h1>
        <p className="text-xs text-dim mt-1">Audit expense claim receipt hashes and authorize corporate reimbursements.</p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="PENDING CLAIMS" value={`${claims.filter(c => !c.reimbursed_at).length}`} tone="amber" />
        <KpiTile label="REIMBURSED CLAIMS" value={`${claims.filter(c => c.reimbursed_at).length}`} tone="mint" />
        <KpiTile label="FLAGGED VIOLATIONS" value={`${claims.filter(c => c.compliance_status === "ViolationFlagged").length}`} tone="rose" />
      </div>

      <ToastBox toast={toast} />

      <GlassCard className="p-5 space-y-4">
        <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Claims Queue</h2>
        {claims.length === 0 ? (
          <p className="text-xs text-faint">No expense claims found.</p>
        ) : (
          <div className="space-y-4">
            {claims.map((c) => (
              <div key={c.id.toString()} className="border border-line bg-glass/20 p-4 rounded-xl space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-3">
                    <span className="font-mono text-xs text-ink font-semibold">Claim #{c.id.toString()}</span>
                    <Chip tone={c.reimbursed_at ? "mint" : "amber"}>
                      {c.reimbursed_at ? "Reimbursed" : "Pending"}
                    </Chip>
                    <Chip tone={c.compliance_status === "ViolationFlagged" ? "rose" : "mint"}>
                      {c.compliance_status}
                    </Chip>
                  </div>
                  <div className="font-mono text-xs font-semibold text-cyan" data-pii>
                    {c.amount.toLocaleString()} {c.currency}
                  </div>
                </div>

                <div className="grid grid-cols-1 md:grid-cols-2 gap-4 text-xs">
                  <div>
                    <span className="block text-[10px] text-faint uppercase">Category & Details</span>
                    <span className="text-dim">{c.category} — {c.justification || "No justification"}</span>
                  </div>
                  <div>
                    <span className="block text-[10px] text-faint uppercase">Receipt SHA-256 Hash</span>
                    <span className="font-mono text-faint break-all" data-pii>{c.receipt_file_hash}</span>
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-3 pt-2 border-t border-line/35">
                  <button
                    onClick={() => handleVerifyReceipt(c.receipt_file_hash)}
                    disabled={verifyingHash[c.receipt_file_hash]}
                    className="px-2.5 py-1 text-[11px] font-semibold bg-violet/15 text-violet rounded-lg hover:bg-violet/25 transition-all disabled:opacity-50"
                  >
                    {verifyingHash[c.receipt_file_hash] ? "Verifying..." : "Verify Hash Integrity"}
                  </button>

                  {verificationResults[c.receipt_file_hash] !== undefined && (
                    <span className={`text-[11px] font-semibold ${verificationResults[c.receipt_file_hash] ? "text-mint" : "text-rose"}`}>
                      {verificationResults[c.receipt_file_hash] ? "✓ Cryptographically Verified" : "✗ Verification Failed"}
                    </span>
                  )}

                  {!c.reimbursed_at && (
                    <div className="ml-auto">
                      {canApprove ? (
                        <button
                          onClick={() => handleReimburse(Number(c.id))}
                          className="px-3 py-1.5 text-xs font-semibold bg-mint text-void rounded-lg hover:bg-mint/80 transition-all"
                        >
                          Approve & Reimburse
                        </button>
                      ) : (
                        <span className="text-[11px] text-faint">
                          🔒 Gated (Requires expense:APPROVE)
                        </span>
                      )}
                    </div>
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
