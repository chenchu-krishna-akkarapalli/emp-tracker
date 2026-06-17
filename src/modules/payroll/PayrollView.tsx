/**
 * PayrollView — 4-tab payroll command centre.
 * Tab 1: Command Center     (EXECUTE_PAY_RUN)
 * Tab 2: Smart Release      (EXECUTE_PAY_RUN)
 * Tab 3: My Pay Centre      (VIEW_PAYSLIPS — all employees)
 * Tab 4: Salary Config      (REVIZE_CONFIG)
 *
 * All financial math is hub-side. This view is read-display + action dispatch.
 */
import { useCallback, useEffect, useState } from "react";
import { transport } from "../../lib/transport";
import {
  Chip,
  GlassCard,
  AuroraButton,
  GhostButton,
  KpiTile,
  ToastBox,
} from "../../components/ui";
import type {
  PayrollPeriodDto,
  PayrollReadinessItemDto,
  PayslipDto,
  SalaryStructureDto,
  EmployeeSalaryDto,
  TaxDeclarationDto,
  PayslipReleaseStatusDto,
  CreatePayrollPeriod,
} from "../../types";

// ── RBAC bits (mirror of auth.rs PayrollClearance) ───────────────────────────
const PAYROLL = {
  VIEW_PAYSLIPS:   0b0001,
  DECLARE_TAX:     0b0010,
  EXECUTE_PAY_RUN: 0b0100,
  REVIZE_CONFIG:   0b1000,
} as const;

function hasBit(mask: number, bit: number) { return (mask & bit) !== 0; }

type TabId = "command" | "release" | "myPay" | "config";

export function PayrollView() {
  const [session, setSession] = useState<{ payroll_clearance: number } | null>(null);
  const [tab, setTab] = useState<TabId>("myPay");
  const [toast, setToast] = useState<{ text: string; kind: "ok" | "err" } | null>(null);

  useEffect(() => {
    transport.currentSession().then((s) => {
      if (s) setSession({ payroll_clearance: s.payroll_clearance ?? 1 });
    });
  }, []);

  const notify = (text: string, kind: "ok" | "err" = "ok") => {
    setToast({ text, kind });
    setTimeout(() => setToast(null), 4000);
  };

  const clearance = session?.payroll_clearance ?? 0;

  const tabs: { id: TabId; label: string; requiredBit: number }[] = [
    { id: "command", label: "Command Center", requiredBit: PAYROLL.EXECUTE_PAY_RUN },
    { id: "release", label: "Smart Release", requiredBit: PAYROLL.EXECUTE_PAY_RUN },
    { id: "myPay", label: "My Pay Centre", requiredBit: PAYROLL.VIEW_PAYSLIPS },
    { id: "config", label: "Salary Config", requiredBit: PAYROLL.REVIZE_CONFIG },
  ];

  if (!session) {
    return (
      <div className="flex items-center justify-center h-48 text-dim text-[13px]">
        Loading payroll…
      </div>
    );
  }

  return (
    <div className="space-y-5 max-w-[900px]">
      {/* Tab bar */}
      <div className="flex gap-1 flex-wrap">
        {tabs.map((t) =>
          hasBit(clearance, t.requiredBit) ? (
            <button
              key={t.id}
              onClick={() => setTab(t.id)}
              className={`px-4 py-2 rounded-lg text-[13px] font-medium transition-colors ${
                tab === t.id
                  ? "bg-cyan/20 text-cyan border border-cyan/30"
                  : "text-dim hover:text-ink hover:bg-white/5"
              }`}
            >
              {t.label}
            </button>
          ) : null
        )}
      </div>

      {toast && <ToastBox toast={toast} />}

      {tab === "command" && hasBit(clearance, PAYROLL.EXECUTE_PAY_RUN) && (
        <CommandCenter notify={notify} />
      )}
      {tab === "release" && hasBit(clearance, PAYROLL.EXECUTE_PAY_RUN) && (
        <SmartRelease notify={notify} />
      )}
      {tab === "myPay" && hasBit(clearance, PAYROLL.VIEW_PAYSLIPS) && (
        <MyPayCentre notify={notify} hasDeclareTax={hasBit(clearance, PAYROLL.DECLARE_TAX)} />
      )}
      {tab === "config" && hasBit(clearance, PAYROLL.REVIZE_CONFIG) && (
        <SalaryConfig notify={notify} />
      )}
    </div>
  );
}

// ── Tab 1: Command Center ─────────────────────────────────────────────────────

function CommandCenter({ notify }: { notify: (m: string, k?: "ok" | "err") => void }) {
  const [periods, setPeriods] = useState<PayrollPeriodDto[]>([]);
  const [selected, setSelected] = useState<PayrollPeriodDto | null>(null);
  const [readiness, setReadiness] = useState<PayrollReadinessItemDto[]>([]);
  const [entries, setEntries] = useState<PayslipDto[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [showNewPeriod, setShowNewPeriod] = useState(false);

  const loadPeriods = useCallback(async () => {
    const ps = await transport.getPayrollPeriods();
    setPeriods(ps);
    if (ps.length > 0 && !selected) setSelected(ps[0]);
  }, [selected]);

  useEffect(() => { loadPeriods(); }, []);

  async function doAction(action: string) {
    if (!selected) return;
    setBusy(action);
    try {
      if (action === "readiness") {
        const r = await transport.computePayrollReadiness(selected.id);
        setReadiness(r.items);
        notify(`Readiness check complete — ${r.items.length} employees scored`);
      } else if (action === "process") {
        const r = await transport.processPayrollRun(selected.id);
        notify(`Processed ${r.processed as number} entries → status: ${r.status as string}`);
        const es = await transport.getPayrollEntries(selected.id);
        setEntries(es);
        loadPeriods();
      } else if (action === "approve") {
        await transport.approvePayrollRun(selected.id);
        notify("Payroll period approved ✓");
        loadPeriods();
      }
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setBusy(null);
    }
  }

  const statusOrder = ["draft", "processing", "review", "approved", "releasing", "paid"];
  const stepIndex = selected ? statusOrder.indexOf(selected.status) : 0;

  return (
    <div className="space-y-4">
      {/* Period selector + new period */}
      <GlassCard className="p-4 flex flex-wrap gap-3 items-center">
        <select
          value={selected?.id ?? ""}
          onChange={(e) => setSelected(periods.find((p) => p.id === e.target.value) ?? null)}
          className="bg-transparent border border-line rounded-lg px-3 py-1.5 text-[13px] text-ink flex-1 min-w-[180px]"
        >
          {periods.map((p) => (
            <option key={p.id} value={p.id}>
              {p.period_label} [{p.status}]
            </option>
          ))}
        </select>
        <AuroraButton onClick={() => setShowNewPeriod(true)}>
          + New Period
        </AuroraButton>
      </GlassCard>

      {showNewPeriod && (
        <NewPeriodForm
          onCancel={() => setShowNewPeriod(false)}
          onCreate={async (req) => {
            await transport.createPayrollPeriod(req);
            notify("Period created");
            setShowNewPeriod(false);
            loadPeriods();
          }}
        />
      )}

      {selected && (
        <>
          {/* Process flow stepper */}
          <GlassCard className="p-4">
            <div className="text-[11px] font-mono text-faint mb-3 tracking-wider">PROCESS FLOW</div>
            <div className="flex gap-1 flex-wrap">
              {statusOrder.map((s, i) => (
                <div key={s} className="flex items-center gap-1">
                  <span
                    className={`px-2.5 py-1 rounded text-[11px] font-medium ${
                      i < stepIndex
                        ? "bg-mint/20 text-mint"
                        : i === stepIndex
                        ? "bg-cyan/20 text-cyan border border-cyan/40"
                        : "text-faint"
                    }`}
                  >
                    {s.charAt(0).toUpperCase() + s.slice(1)}
                  </span>
                  {i < statusOrder.length - 1 && (
                    <span className="text-faint text-[10px]">→</span>
                  )}
                </div>
              ))}
            </div>
          </GlassCard>

          {/* KPI row */}
          <div className="grid grid-cols-3 gap-3">
            <KpiTile label="Total Gross" value={`₹${(selected.total_gross / 100).toFixed(0)}K`} />
            <KpiTile label="Total Net" value={`₹${(selected.total_net / 100).toFixed(0)}K`} />
            <KpiTile label="Employees" value={String(selected.entry_count)} />
          </div>

          {/* Action bar */}
          <GlassCard className="p-4 flex flex-wrap gap-3">
            <AuroraButton
              onClick={() => doAction("readiness")}
              disabled={!!busy}
                         >
              {busy === "readiness" ? "Checking…" : "⚡ Check Readiness"}
            </AuroraButton>
            <AuroraButton
              onClick={() => doAction("process")}
              disabled={!!busy || !["draft", "review"].includes(selected.status)}
                         >
              {busy === "process" ? "Processing…" : "▶ Process Run"}
            </AuroraButton>
            <AuroraButton
              onClick={() => doAction("approve")}
              disabled={!!busy || selected.status !== "review"}
                         >
              {busy === "approve" ? "Approving…" : "✓ Approve"}
            </AuroraButton>
          </GlassCard>

          {/* Readiness grid */}
          {readiness.length > 0 && (
            <GlassCard className="p-4">
              <div className="text-[11px] font-mono text-faint mb-3 tracking-wider">READINESS SCORES</div>
              <div className="space-y-2">
                {readiness.map((item) => (
                  <ReadinessRow key={item.employee_id} item={item} />
                ))}
              </div>
            </GlassCard>
          )}

          {/* Entries preview */}
          {entries.length > 0 && (
            <GlassCard className="p-4">
              <div className="text-[11px] font-mono text-faint mb-3 tracking-wider">PAY ENTRIES</div>
              <div className="overflow-x-auto">
                <table className="w-full text-[12px]">
                  <thead>
                    <tr className="text-faint text-left border-b border-line">
                      <th className="pb-2 pr-4">Employee</th>
                      <th className="pb-2 pr-4 text-right">Gross</th>
                      <th className="pb-2 pr-4 text-right">Net</th>
                      <th className="pb-2 pr-4 text-right">Variance</th>
                      <th className="pb-2">Flags</th>
                      <th className="pb-2">Status</th>
                    </tr>
                  </thead>
                  <tbody>
                    {entries.map((e) => (
                      <EntryRow key={e.id} entry={e} />
                    ))}
                  </tbody>
                </table>
              </div>
            </GlassCard>
          )}
        </>
      )}
    </div>
  );
}

function ReadinessRow({ item }: { item: PayrollReadinessItemDto }) {
  const color = item.score >= 80 ? "text-mint" : item.score >= 60 ? "text-amber" : "text-rose";
  return (
    <div className="flex items-center gap-3 py-1.5 border-b border-line/40 last:border-0">
      <div className="w-32 text-[12px] truncate">{item.full_name}</div>
      <div className={`font-mono text-[13px] font-semibold ${color} w-10`}>{item.score}</div>
      <div className="flex gap-1 flex-wrap flex-1">
        {item.flags.map((f) => (
          <Chip key={f} tone="rose">{f}</Chip>
        ))}
        {item.is_auto_eligible && <Chip tone="mint">AUTO-ELIGIBLE</Chip>}
      </div>
    </div>
  );
}

function EntryRow({ entry }: { entry: PayslipDto }) {
  const varColor =
    entry.variance_pct == null
      ? ""
      : entry.variance_pct > 0
      ? "text-cyan"
      : entry.variance_pct < -20
      ? "text-rose"
      : "text-dim";
  return (
    <tr className="border-b border-line/30 last:border-0">
      <td className="py-1.5 pr-4">{entry.full_name}</td>
      <td className="py-1.5 pr-4 text-right font-mono">₹{entry.gross_salary.toFixed(0)}</td>
      <td className="py-1.5 pr-4 text-right font-mono text-mint">₹{entry.net_salary.toFixed(0)}</td>
      <td className={`py-1.5 pr-4 text-right font-mono text-[11px] ${varColor}`}>
        {entry.variance_pct != null ? `${entry.variance_pct > 0 ? "+" : ""}${entry.variance_pct.toFixed(1)}%` : "—"}
      </td>
      <td className="py-1.5 pr-4">
        {entry.anomaly_flags
          .split(",")
          .filter(Boolean)
          .map((f) => <Chip key={f} tone="rose">{f}</Chip>)}
      </td>
      <td className="py-1.5">
        <Chip tone={entry.status === "approved" ? "mint" : entry.status === "reviewed" ? "cyan" : "dim"}>
          {entry.status}
        </Chip>
      </td>
    </tr>
  );
}

function NewPeriodForm({
  onCancel,
  onCreate,
}: {
  onCancel: () => void;
  onCreate: (req: CreatePayrollPeriod) => Promise<void>;
}) {
  const [form, setForm] = useState<CreatePayrollPeriod>({
    period_label: "",
    start_date: "",
    end_date: "",
    process_mode: "auto",
  });
  const [busy, setBusy] = useState(false);

  return (
    <GlassCard className="p-4 space-y-3">
      <div className="text-[13px] font-semibold">New Pay Period</div>
      <div className="grid grid-cols-2 gap-3">
        <input
          placeholder="Label e.g. June 2026"
          value={form.period_label}
          onChange={(e) => setForm((f) => ({ ...f, period_label: e.target.value }))}
          className="col-span-2 bg-transparent border border-line rounded-lg px-3 py-1.5 text-[13px]"
        />
        <input
          type="date"
          value={form.start_date}
          onChange={(e) => setForm((f) => ({ ...f, start_date: e.target.value }))}
          className="bg-transparent border border-line rounded-lg px-3 py-1.5 text-[13px]"
        />
        <input
          type="date"
          value={form.end_date}
          onChange={(e) => setForm((f) => ({ ...f, end_date: e.target.value }))}
          className="bg-transparent border border-line rounded-lg px-3 py-1.5 text-[13px]"
        />
        <select
          value={form.process_mode}
          onChange={(e) => setForm((f) => ({ ...f, process_mode: e.target.value as CreatePayrollPeriod["process_mode"] }))}
          className="col-span-2 bg-transparent border border-line rounded-lg px-3 py-1.5 text-[13px]"
        >
          <option value="auto">⚡ Full Auto</option>
          <option value="hybrid">🤝 Hybrid (auto green, manual flagged)</option>
          <option value="manual">🔍 Manual Review</option>
        </select>
      </div>
      <div className="flex gap-2">
        <AuroraButton
                   disabled={busy || !form.period_label || !form.start_date || !form.end_date}
          onClick={async () => {
            setBusy(true);
            await onCreate(form);
            setBusy(false);
          }}
        >
          {busy ? "Creating…" : "Create Period"}
        </AuroraButton>
        <GhostButton onClick={onCancel}>Cancel</GhostButton>
      </div>
    </GlassCard>
  );
}

// ── Tab 2: Smart Release ──────────────────────────────────────────────────────

function SmartRelease({ notify }: { notify: (m: string, k?: "ok" | "err") => void }) {
  const [periods, setPeriods] = useState<PayrollPeriodDto[]>([]);
  const [selected, setSelected] = useState<PayrollPeriodDto | null>(null);
  const [releaseStatus, setReleaseStatus] = useState<PayslipReleaseStatusDto[]>([]);
  const [mode, setMode] = useState<"immediate" | "scheduled">("immediate");
  const [scheduledAt, setScheduledAt] = useState("");
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<number | null>(null);

  useEffect(() => {
    transport.getPayrollPeriods("approved").then((ps) => {
      setPeriods(ps);
      if (ps.length > 0) setSelected(ps[0]);
    });
  }, []);

  useEffect(() => {
    if (selected) {
      transport.getPayslipReleaseStatus(selected.id).then(setReleaseStatus).catch(() => {});
    }
  }, [selected]);

  async function doRelease() {
    if (!selected) return;
    setBusy(true);
    setProgress(0);
    try {
      const result = await transport.schedulePayslipRelease({
        period_id: selected.id,
        scheduled_at: mode === "scheduled" ? scheduledAt || null : null,
      });
      setProgress(100);
      const r = result as { released: number; immediate: boolean };
      notify(
        r.immediate
          ? `${r.released} payslips released — emails + notifications sent`
          : `${r.released} payslips scheduled for ${scheduledAt}`
      );
      transport.getPayslipReleaseStatus(selected.id).then(setReleaseStatus);
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setBusy(false);
      setTimeout(() => setProgress(null), 2000);
    }
  }

  return (
    <div className="space-y-4">
      <GlassCard className="p-4 space-y-3">
        <div className="flex gap-3 flex-wrap items-center">
          <select
            value={selected?.id ?? ""}
            onChange={(e) => setSelected(periods.find((p) => p.id === e.target.value) ?? null)}
            className="bg-transparent border border-line rounded-lg px-3 py-1.5 text-[13px] flex-1 min-w-[180px]"
          >
            {periods.map((p) => <option key={p.id} value={p.id}>{p.period_label}</option>)}
          </select>

          {/* Release mode toggle */}
          <div className="flex gap-2">
            {(["immediate", "scheduled"] as const).map((m) => (
              <button
                key={m}
                onClick={() => setMode(m)}
                className={`px-3 py-1.5 rounded-lg text-[12px] border transition-colors ${
                  mode === m
                    ? "border-cyan/40 bg-cyan/10 text-cyan"
                    : "border-line text-dim hover:text-ink"
                }`}
              >
                {m === "immediate" ? "⚡ Immediate" : "📅 Scheduled"}
              </button>
            ))}
          </div>
        </div>

        {mode === "scheduled" && (
          <input
            type="datetime-local"
            value={scheduledAt}
            onChange={(e) => setScheduledAt(e.target.value)}
            className="bg-transparent border border-line rounded-lg px-3 py-1.5 text-[13px] w-64"
          />
        )}

        {progress !== null && (
          <div className="h-1.5 bg-line rounded-full overflow-hidden">
            <div
              className="h-full bg-gradient-to-r from-cyan to-violet transition-all duration-1000"
              style={{ width: `${progress}%` }}
            />
          </div>
        )}

        <div className="flex gap-2 flex-wrap">
          <AuroraButton onClick={doRelease} disabled={busy || !selected}>
            {busy ? "Releasing…" : mode === "immediate" ? "⚡ Release All Now" : "📅 Schedule All"}
          </AuroraButton>
        </div>
      </GlassCard>

      {/* Release status grid */}
      {releaseStatus.length > 0 && (
        <GlassCard className="p-4">
          <div className="text-[11px] font-mono text-faint mb-3 tracking-wider">RELEASE STATUS</div>
          <div className="space-y-2">
            {releaseStatus.map((r) => (
              <div key={r.employee_id} className="flex items-center justify-between py-1.5 border-b border-line/30 last:border-0">
                <div>
                  <div className="text-[13px]">{r.full_name}</div>
                  <div className="text-[11px] text-faint font-mono">{r.employee_code}</div>
                </div>
                <div className="text-right">
                  <Chip
                    tone={r.status === "released" ? "mint" : r.status === "scheduled" ? "amber" : "dim"}
                                     >
                    {r.status}
                  </Chip>
                  {r.released_at && (
                    <div className="text-[10px] text-faint mt-1">
                      {new Date(r.released_at).toLocaleString()}
                    </div>
                  )}
                </div>
              </div>
            ))}
          </div>
        </GlassCard>
      )}
    </div>
  );
}

// ── Tab 3: My Pay Centre ──────────────────────────────────────────────────────

function MyPayCentre({
  notify,
  hasDeclareTax,
}: {
  notify: (m: string, k?: "ok" | "err") => void;
  hasDeclareTax: boolean;
}) {
  const [periods, setPeriods] = useState<PayrollPeriodDto[]>([]);
  const [selectedId, setSelectedId] = useState("");
  const [payslip, setPayslip] = useState<PayslipDto | null>(null);
  const [taxDecl, setTaxDecl] = useState<TaxDeclarationDto | null>(null);
  const [taxForm, setTaxForm] = useState({ fiscal_year: "2026-27", section_80c: 0, section_80d: 0, hra_exemption: 0 });
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    transport.getPayrollPeriods().then((ps) => {
      setPeriods(ps.filter((p) => ["approved", "releasing", "paid"].includes(p.status)));
      if (ps.length > 0) setSelectedId(ps[0].id);
    });
    if (hasDeclareTax) {
      transport.getTaxDeclaration().then((t) => {
        if (t) {
          setTaxDecl(t);
          setTaxForm({
            fiscal_year: t.fiscal_year,
            section_80c: t.section_80c,
            section_80d: t.section_80d,
            hra_exemption: t.hra_exemption,
          });
        }
      });
    }
  }, [hasDeclareTax]);

  useEffect(() => {
    if (!selectedId) { setPayslip(null); return; }
    transport.getMyPayslip(selectedId).then(setPayslip).catch(() => setPayslip(null));
  }, [selectedId]);

  // Live TDS preview
  const estimatedTds =
    taxForm.section_80c + taxForm.section_80d > 0 && payslip
      ? Math.max(
          0,
          (((payslip.gross_salary * 12 - taxForm.section_80c - taxForm.section_80d - 250_000) * 0.1) / 12)
        )
      : null;

  async function saveDecl() {
    setLoading(true);
    try {
      await transport.submitTaxDeclaration(taxForm);
      notify("Tax declaration saved ✓");
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setLoading(false);
    }
  }

  if (!payslip) {
    return (
      <GlassCard className="p-5 space-y-3">
        <div className="text-[13px] text-dim">Select a period to view your payslip</div>
        <select
          value={selectedId}
          onChange={(e) => setSelectedId(e.target.value)}
          className="bg-transparent border border-line rounded-lg px-3 py-1.5 text-[13px] w-full"
        >
          <option value="">— Select period —</option>
          {periods.map((p) => <option key={p.id} value={p.id}>{p.period_label} [{p.status}]</option>)}
        </select>
      </GlassCard>
    );
  }

  const totalDeductions =
    payslip.lop_deduction + payslip.pf_employee + payslip.esi_employee + payslip.pt + payslip.tds;
  const efficiency = payslip.gross_salary > 0 ? (payslip.net_salary / payslip.gross_salary) * 100 : 0;

  return (
    <div className="space-y-4">
      {/* Period selector */}
      <GlassCard className="p-4 flex gap-3 items-center">
        <select
          value={selectedId}
          onChange={(e) => setSelectedId(e.target.value)}
          className="bg-transparent border border-line rounded-lg px-3 py-1.5 text-[13px] flex-1"
        >
          {periods.map((p) => <option key={p.id} value={p.id}>{p.period_label}</option>)}
        </select>
        <Chip tone={payslip.status === "paid" ? "mint" : "amber"}>{payslip.status}</Chip>
      </GlassCard>

      {/* Payslip breakdown */}
      <GlassCard className="p-5">
        <div className="grid grid-cols-2 gap-6">
          {/* Earnings */}
          <div>
            <div className="text-[10px] font-mono tracking-wider text-cyan mb-3">EARNINGS</div>
            <PayslipRow label="Basic Pay" value={payslip.basic_pay} />
            <PayslipRow label="HRA" value={payslip.hra} />
            <PayslipRow label="Special Allowance" value={payslip.special_allowance} />
            <div className="mt-2 pt-2 border-t border-line">
              <PayslipRow label="Gross" value={payslip.gross_salary} bold />
            </div>
          </div>

          {/* Deductions */}
          <div>
            <div className="text-[10px] font-mono tracking-wider text-rose-400 mb-3">DEDUCTIONS</div>
            {payslip.lop_days > 0 && (
              <PayslipRow label={`LOP (${payslip.lop_days}d)`} value={payslip.lop_deduction} deduction />
            )}
            <PayslipRow label="PF (Employee)" value={payslip.pf_employee} deduction />
            {payslip.esi_employee > 0 && (
              <PayslipRow label="ESI" value={payslip.esi_employee} deduction />
            )}
            {payslip.pt > 0 && (
              <PayslipRow label="Prof. Tax" value={payslip.pt} deduction />
            )}
            {payslip.tds > 0 && (
              <PayslipRow label="TDS" value={payslip.tds} deduction />
            )}
            <div className="mt-2 pt-2 border-t border-line">
              <PayslipRow label="Total Deductions" value={totalDeductions} deduction bold />
            </div>
          </div>
        </div>

        {/* Net pay + efficiency */}
        <div className="mt-5 p-4 rounded-xl border border-cyan/20 bg-cyan/5 space-y-2">
          <div className="flex items-baseline justify-between">
            <span className="text-[12px] text-faint">NET PAY</span>
            {payslip.variance_pct != null && (
              <Chip tone={payslip.variance_pct >= 0 ? "mint" : "rose"}>
                {payslip.variance_pct >= 0 ? "↑" : "↓"} {Math.abs(payslip.variance_pct).toFixed(1)}% vs last
              </Chip>
            )}
          </div>
          <div className="font-display text-[28px] font-bold text-cyan">
            ₹{payslip.net_salary.toFixed(2)}
          </div>
          <div className="h-1.5 bg-line rounded-full overflow-hidden">
            <div
              className="h-full bg-gradient-to-r from-cyan to-violet rounded-full"
              style={{ width: `${efficiency.toFixed(1)}%` }}
            />
          </div>
          <div className="text-[11px] text-faint">
            {efficiency.toFixed(1)}% pay efficiency after deductions
          </div>
        </div>

        {/* Actions */}
        <div className="flex gap-2 mt-4">
          <AuroraButton
                       onClick={() => { window.open(transport.getPayslipDownloadUrl(payslip.period_id), "_blank"); }}
          >
            📥 Download Payslip
          </AuroraButton>
        </div>
      </GlassCard>

      {/* Tax declaration panel */}
      {hasDeclareTax && (
        <GlassCard className="p-4 space-y-3">
          <div className="text-[11px] font-mono tracking-wider text-faint">
            TAX DECLARATION — FY {taxForm.fiscal_year}
          </div>
          <div className="grid grid-cols-3 gap-3">
            <TaxField
              label="80C"
              max={150000}
              value={taxForm.section_80c}
              onChange={(v) => setTaxForm((f) => ({ ...f, section_80c: v }))}
            />
            <TaxField
              label="80D"
              max={75000}
              value={taxForm.section_80d}
              onChange={(v) => setTaxForm((f) => ({ ...f, section_80d: v }))}
            />
            <TaxField
              label="HRA Exempt"
              max={1000000}
              value={taxForm.hra_exemption}
              onChange={(v) => setTaxForm((f) => ({ ...f, hra_exemption: v }))}
            />
          </div>
          {estimatedTds !== null && (
            <div className="text-[12px] text-dim">
              Estimated TDS: <strong className="text-mint">₹{estimatedTds.toFixed(2)}/month</strong>
              {taxDecl && (
                <span className="text-faint ml-2">
                  (was ₹{payslip.tds.toFixed(2)})
                </span>
              )}
            </div>
          )}
          <AuroraButton onClick={saveDecl} disabled={loading}>
            {loading ? "Saving…" : "Save Declaration"}
          </AuroraButton>
        </GlassCard>
      )}
    </div>
  );
}

function PayslipRow({
  label,
  value,
  deduction = false,
  bold = false,
}: {
  label: string;
  value: number;
  deduction?: boolean;
  bold?: boolean;
}) {
  return (
    <div className={`flex justify-between py-1 ${bold ? "font-semibold" : ""} text-[13px]`}>
      <span className="text-dim">{label}</span>
      <span className={deduction ? "text-rose-400" : "text-ink"}>
        {deduction ? "-" : ""}₹{value.toFixed(2)}
      </span>
    </div>
  );
}

function TaxField({
  label,
  max,
  value,
  onChange,
}: {
  label: string;
  max: number;
  value: number;
  onChange: (v: number) => void;
}) {
  return (
    <div className="space-y-1">
      <label className="text-[11px] text-faint">{label}</label>
      <input
        type="number"
        min={0}
        max={max}
        step={1000}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        className="w-full bg-transparent border border-line rounded-lg px-3 py-1.5 text-[13px]"
      />
    </div>
  );
}

// ── Tab 4: Salary Config ──────────────────────────────────────────────────────

function SalaryConfig(_: { notify: (m: string, k?: "ok" | "err") => void }) {
  const [structures, setStructures] = useState<SalaryStructureDto[]>([]);
  const [salaries, setSalaries] = useState<EmployeeSalaryDto[]>([]);

  useEffect(() => {
    Promise.all([transport.getSalaryStructures(), transport.getEmployeeSalaries()]).then(
      ([s, e]) => { setStructures(s); setSalaries(e); }
    );
  }, []);

  return (
    <div className="space-y-4">
      {/* Structure cards */}
      <GlassCard className="p-4">
        <div className="text-[11px] font-mono text-faint mb-3 tracking-wider">SALARY STRUCTURES</div>
        <div className="grid grid-cols-2 gap-3 sm:grid-cols-3">
          {structures.map((s) => (
            <div key={s.id} className="border border-line rounded-lg p-3 space-y-1.5">
              <div className="font-semibold text-[13px]">{s.name}</div>
              <div className="text-[11px] text-faint space-y-0.5">
                <div>Basic: {(s.basic_pct * 100).toFixed(0)}%</div>
                <div>HRA: {(s.hra_pct * 100).toFixed(0)}%</div>
                <div>Special: {(s.special_pct * 100).toFixed(0)}%</div>
                <div>PT: ₹{s.pt_monthly}/mo</div>
              </div>
            </div>
          ))}
        </div>
      </GlassCard>

      {/* Employee CTC assignment */}
      <GlassCard className="p-4">
        <div className="text-[11px] font-mono text-faint mb-3 tracking-wider">EMPLOYEE CTC ASSIGNMENTS</div>
        <div className="overflow-x-auto">
          <table className="w-full text-[12px]">
            <thead>
              <tr className="text-faint text-left border-b border-line">
                <th className="pb-2 pr-4">Employee</th>
                <th className="pb-2 pr-4">Structure</th>
                <th className="pb-2 pr-4 text-right">Annual CTC</th>
                <th className="pb-2">Effective From</th>
              </tr>
            </thead>
            <tbody>
              {salaries.map((s) => (
                <tr key={`${s.employee_id}-${s.effective_from}`} className="border-b border-line/30 last:border-0">
                  <td className="py-1.5 pr-4">
                    <div>{s.full_name}</div>
                    <div className="text-[10px] text-faint font-mono">{s.employee_code}</div>
                  </td>
                  <td className="py-1.5 pr-4">{s.structure_name}</td>
                  <td className="py-1.5 pr-4 text-right font-mono">₹{s.annual_ctc.toLocaleString()}</td>
                  <td className="py-1.5 text-faint">{s.effective_from}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </GlassCard>
    </div>
  );
}
