import { useState, useEffect } from "react";
import { GlassCard, Chip, KpiTile, AuroraButton, ToastBox, type Toast } from "../../components/ui";
import { PulseBars } from "../../components/charts";
import { transport } from "../../lib/transport";
import type { TravelTripDto, ExpenseClaimDto, SessionDto } from "../../types";

const CAPS = {
  Travel: 15000,
  Lodging: 8000,
  Meals: 3000,
  Incidentals: 1500
};

export function TravelTripConsole() {
  const [activeTab, setActiveTab] = useState<"trips" | "claims">("trips");
  const [trips, setTrips] = useState<TravelTripDto[]>([]);
  const [claims, setClaims] = useState<ExpenseClaimDto[]>([]);
  const [session, setSession] = useState<SessionDto | null>(null);

  // Form states - Trip
  const [purpose, setPurpose] = useState("");
  const [destination, setDestination] = useState("");
  const [startDate, setStartDate] = useState("");
  const [endDate, setEndDate] = useState("");

  // Form states - Claim
  const [selectedTripId, setSelectedTripId] = useState("");
  const [category, setCategory] = useState<"Travel" | "Lodging" | "Meals" | "Incidentals">("Meals");
  const [amountStr, setAmountStr] = useState("");
  const [justification, setJustification] = useState("");
  const [toast, setToast] = useState<Toast>(null);

  // Verification state
  const [receiptToVerify, setReceiptToVerify] = useState("");
  const [verifyResult, setVerifyResult] = useState<string | null>(null);

  const loadData = async () => {
    try {
      const s = await transport.currentSession();
      setSession(s);

      const t = await transport.getTravelTrips();
      setTrips(t);

      const c = await transport.getExpenseClaims();
      setClaims(c);
      
      if (t.length > 0) {
        setSelectedTripId(t[0].id.toString());
      }
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load travel/expense data." });
    }
  };

  useEffect(() => {
    loadData();
  }, []);

  const handleCreateTrip = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!purpose || !destination || !startDate || !endDate) {
      setToast({ kind: "err", text: "Please populate all trip fields." });
      return;
    }
    try {
      await transport.submitTripRequest(purpose, destination, startDate, endDate);
      setPurpose("");
      setDestination("");
      setStartDate("");
      setEndDate("");
      setToast({ kind: "ok", text: "Trip request registered under Draft status." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to submit trip." });
    }
  };

  const handleCreateClaim = async (e: React.FormEvent) => {
    e.preventDefault();
    const amt = parseFloat(amountStr);
    if (!selectedTripId || isNaN(amt) || amt <= 0 || !justification) {
      setToast({ kind: "err", text: "Please supply valid trip selection, positive amount, and justification." });
      return;
    }

    try {
      await transport.submitExpenseClaim(Number(selectedTripId), category, amt, justification);
      setAmountStr("");
      setJustification("");
      
      const cap = CAPS[category];
      if (amt > cap) {
        setToast({ kind: "err", text: `Claim submitted but flagged: ${category} cap is ₹${cap.toLocaleString()}. Justification required.` });
      } else {
        setToast({ kind: "ok", text: "Expense claim submitted successfully." });
      }
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to submit claim." });
    }
  };

  const handleReimburse = async (claimId: number) => {
    try {
      await transport.processReimbursement(claimId);
      setToast({ kind: "ok", text: "Expense claim reimbursed successfully." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to reimburse claim." });
    }
  };

  const handleVerifyHash = async () => {
    if (!receiptToVerify) {
      setToast({ kind: "err", text: "Please supply a receipt hash to verify." });
      return;
    }
    try {
      const exists = await transport.verifyReceiptHash(receiptToVerify);
      setVerifyResult(exists ? "VALID RECEIPT IN LEDGER ✓" : "HASH NOT FOUND IN DATABASE ✗");
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to verify receipt hash." });
    }
  };

  const totalClaimed = claims.reduce((sum, c) => sum + c.amount, 0);
  const flaggedCount = claims.filter(c => c.compliance_status === "ViolationFlagged").length;
  const compliantCount = claims.length - flaggedCount;

  // Chart data: sums by category
  const categories: Array<"Travel" | "Lodging" | "Meals" | "Incidentals"> = ["Travel", "Lodging", "Meals", "Incidentals"];
  const sumsByCategory = categories.map(cat => claims.filter(c => c.category === cat).reduce((sum, c) => sum + c.amount, 0));

  const canCreateTrip = session?.permissions.includes("expense:CREATE");
  const canReimburse = session?.permissions.includes("expense:APPROVE") || session?.permissions.includes("expense:UPDATE");

  return (
    <div className="max-w-[1100px] space-y-6">
      <div className="flex items-center justify-between border-b border-line pb-4">
        <div>
          <h1 className="font-display text-xl font-bold text-ink">Travel Trips & Expense Claimer</h1>
          <p className="text-xs text-dim mt-1">Submit travel requests, claim compliance-checked expenses, and audit logs.</p>
        </div>
        <div className="flex bg-glass rounded-xl p-1 border border-line">
          <button
            onClick={() => setActiveTab("trips")}
            className={`px-4 py-1.5 text-xs font-semibold rounded-lg transition-all ${
              activeTab === "trips" ? "bg-cyan/15 text-cyan" : "text-faint hover:text-ink"
            }`}
          >
            Trip Requests
          </button>
          <button
            onClick={() => setActiveTab("claims")}
            className={`px-4 py-1.5 text-xs font-semibold rounded-lg transition-all ${
              activeTab === "claims" ? "bg-cyan/15 text-cyan" : "text-faint hover:text-ink"
            }`}
          >
            Expense Claims
          </button>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="TOTAL REIMBURSED EXPENSES" value={`₹${totalClaimed.toLocaleString()}`} tone="cyan" pii={true} />
        <KpiTile label="COMPLIANT SUBMISSIONS" value={`${compliantCount} Claims`} tone="mint" />
        <KpiTile label="FLAGGED POLICY VIOLATIONS" value={`${flaggedCount} Violations`} tone="rose" />
      </div>

      <ToastBox toast={toast} />

      {activeTab === "trips" ? (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
          <GlassCard className="p-5 lg:col-span-2 space-y-4">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Active Trips</h2>
            <div className="overflow-x-auto">
              <table className="w-full text-left border-collapse text-xs">
                <thead>
                  <tr className="border-b border-line text-faint">
                    <th className="py-2.5">Purpose</th>
                    <th className="py-2.5">Destination</th>
                    <th className="py-2.5">Dates</th>
                    <th className="py-2.5">Status</th>
                  </tr>
                </thead>
                <tbody>
                  {trips.map((t) => (
                    <tr key={t.id.toString()} className="border-b border-line/35 text-dim hover:text-ink">
                      <td className="py-3 font-semibold">{t.purpose}</td>
                      <td className="py-3">{t.destination}</td>
                      <td className="py-3 font-mono">{t.start_date} to {t.end_date}</td>
                      <td className="py-3">
                        <Chip tone={t.status === "Approved" ? "mint" : t.status === "Closed" ? "dim" : "amber"}>
                          {t.status}
                        </Chip>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </GlassCard>

          <GlassCard className="p-5 space-y-4">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Submit Trip Request</h2>
            {canCreateTrip ? (
              <form onSubmit={handleCreateTrip} className="space-y-3.5">
                <div>
                  <label className="block text-[11px] font-mono text-faint mb-1.5">PURPOSE</label>
                  <input
                    type="text"
                    placeholder="e.g. Tauri v2 Core Sync"
                    value={purpose}
                    onChange={(e) => setPurpose(e.target.value)}
                    className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-mono text-faint mb-1.5">DESTINATION</label>
                  <input
                    type="text"
                    placeholder="e.g. Bengaluru Dev Center"
                    value={destination}
                    onChange={(e) => setDestination(e.target.value)}
                    className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-mono text-faint mb-1.5">START DATE</label>
                  <input
                    type="date"
                    value={startDate}
                    onChange={(e) => setStartDate(e.target.value)}
                    className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-mono text-faint mb-1.5">END DATE</label>
                  <input
                    type="date"
                    value={endDate}
                    onChange={(e) => setEndDate(e.target.value)}
                    className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                  />
                </div>
                <AuroraButton type="submit" className="w-full py-2.5 text-xs">
                  Propose Trip
                </AuroraButton>
              </form>
            ) : (
              <div className="text-xs text-faint py-8 text-center flex flex-col items-center justify-center gap-2">
                <span>🔒 Action Locked</span>
                <span className="text-[10px]">Requires expense:CREATE clearance.</span>
              </div>
            )}
          </GlassCard>
        </div>
      ) : (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
          <GlassCard className="p-5 lg:col-span-2 space-y-5">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Expense Claims Ledger</h2>
              <div className="flex gap-2">
                <input
                  type="text"
                  placeholder="Verify receipt SHA-256..."
                  value={receiptToVerify}
                  onChange={(e) => setReceiptToVerify(e.target.value)}
                  className="rounded-xl border border-line bg-glass px-3 py-1 text-xs text-ink outline-none w-48"
                />
                <button
                  onClick={handleVerifyHash}
                  className="px-3 py-1 bg-cyan/15 text-cyan hover:bg-cyan/25 rounded-xl text-xs font-semibold"
                >
                  Verify
                </button>
              </div>
            </div>

            {verifyResult && (
              <div className="p-2 border border-line bg-glasshi/30 rounded-xl text-xs font-mono text-center text-cyan">
                {verifyResult}
              </div>
            )}

            <div className="overflow-x-auto">
              <table className="w-full text-left border-collapse text-xs">
                <thead>
                  <tr className="border-b border-line text-faint">
                    <th className="py-2.5">Category</th>
                    <th className="py-2.5">Amount</th>
                    <th className="py-2.5">Receipt Hash</th>
                    <th className="py-2.5">Compliance</th>
                    <th className="py-2.5">Action</th>
                  </tr>
                </thead>
                <tbody>
                  {claims.map((c) => (
                    <tr key={c.id.toString()} className="border-b border-line/35 text-dim hover:text-ink">
                      <td className="py-3 font-semibold">{c.category}</td>
                      <td className="py-3 font-mono text-cyan" data-pii>₹{c.amount.toLocaleString()}</td>
                      <td className="py-3 font-mono text-[10px] text-faint truncate max-w-48" title={c.receipt_file_hash}>
                        {c.receipt_file_hash}
                      </td>
                      <td className="py-3">
                        <Chip tone={c.compliance_status === "ViolationFlagged" ? "rose" : "mint"}>
                          {c.compliance_status}
                        </Chip>
                      </td>
                      <td className="py-3">
                        {c.reimbursed_at ? (
                          <Chip tone="dim">Reimbursed</Chip>
                        ) : canReimburse ? (
                          <button
                            onClick={() => handleReimburse(Number(c.id))}
                            className="px-2 py-1 bg-mint/15 text-mint rounded-lg text-xs hover:bg-mint/25 font-semibold"
                          >
                            Reimburse
                          </button>
                        ) : (
                          <span className="text-faint">🔒 Pending</span>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </GlassCard>

          <div className="space-y-6">
            <GlassCard className="p-5 space-y-4">
              <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Expense Claim Distribution</h2>
              <div className="h-40 flex items-center justify-center">
                <PulseBars series={sumsByCategory} labels={categories} label="Expenses" />
              </div>
            </GlassCard>

            <GlassCard className="p-5 space-y-4">
              <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Claim Expense</h2>
              {canCreateTrip ? (
                <form onSubmit={handleCreateClaim} className="space-y-3.5">
                  <div>
                    <label className="block text-[11px] font-mono text-faint mb-1.5">ASSOCIATED TRIP ID</label>
                    <select
                      value={selectedTripId}
                      onChange={(e) => setSelectedTripId(e.target.value)}
                      className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                    >
                      {trips.map((t) => (
                        <option key={t.id.toString()} value={t.id.toString()} className="bg-sheet">
                          {t.purpose} ({t.destination})
                        </option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <label className="block text-[11px] font-mono text-faint mb-1.5">CATEGORY</label>
                    <select
                      value={category}
                      onChange={(e) => setCategory(e.target.value as any)}
                      className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                    >
                      {categories.map((c) => (
                        <option key={c} value={c} className="bg-sheet">
                          {c} (Cap: ₹{CAPS[c].toLocaleString()})
                        </option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <label className="block text-[11px] font-mono text-faint mb-1.5">AMOUNT (₹)</label>
                    <input
                      type="number"
                      placeholder="e.g. 5000"
                      value={amountStr}
                      onChange={(e) => setAmountStr(e.target.value)}
                      className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60"
                    />
                  </div>
                  <div>
                    <label className="block text-[11px] font-mono text-faint mb-1.5">JUSTIFICATION</label>
                    <textarea
                      placeholder="Required for policy violations..."
                      value={justification}
                      onChange={(e) => setJustification(e.target.value)}
                      rows={3}
                      className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-xs text-ink placeholder:text-faint outline-none focus:border-cyan/60 resize-none"
                    />
                  </div>
                  <AuroraButton type="submit" className="w-full py-2.5 text-xs">
                    Commit Claim to Ledger
                  </AuroraButton>
                </form>
              ) : (
                <div className="text-xs text-faint py-8 text-center flex flex-col items-center justify-center gap-2">
                  <span>🔒 Action Locked</span>
                  <span className="text-[10px]">Requires expense:CREATE clearance.</span>
                </div>
              )}
            </GlassCard>
          </div>
        </div>
      )}
    </div>
  );
}
