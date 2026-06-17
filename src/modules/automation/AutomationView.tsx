import { useState } from "react";
import { GlassCard, AuroraButton, GhostButton, Chip } from "../../components/ui";

interface Rule {
  id: string;
  name: string;
  trigger: string;
  criteria: string;
  actions: string[];
  active: boolean;
}

interface LogEntry {
  timestamp: string;
  ruleName: string;
  event: string;
  status: "success" | "warning" | "error";
  details: string;
}

export function AutomationView() {
  const [rules, setRules] = useState<Rule[]>([
    {
      id: "rule-1",
      name: "Auto Onboarding Checklist",
      trigger: "Employee Hired",
      criteria: "department == 'Engineering'",
      actions: ["Assign Shift: General", "Allocate Assets (Laptop)", "Notify Manager"],
      active: true,
    },
    {
      id: "rule-2",
      name: "High Net Payslip Review Interceptor",
      trigger: "Payslip Approved",
      criteria: "net_salary > 150000",
      actions: ["Hold Release", "Flag Anomaly: Manual Review Required", "Email Auditor"],
      active: true,
    },
    {
      id: "rule-3",
      name: "SLA Warning Escaler",
      trigger: "Leave Pending > 48h",
      criteria: "status == 'PendingManager'",
      actions: ["Escalate to L2 Manager", "Send Push Notification"],
      active: false,
    },
  ]);

  const [logs, setLogs] = useState<LogEntry[]>([
    {
      timestamp: new Date(Date.now() - 500000).toISOString(),
      ruleName: "Auto Onboarding Checklist",
      event: "Employee EMP-0004 Hired",
      status: "success",
      details: "Checklist created: 5 tasks assigned to Engineering template. Shift set to General.",
    },
    {
      timestamp: new Date(Date.now() - 250000).toISOString(),
      ruleName: "High Net Payslip Review Interceptor",
      event: "Payslip Approved (EMP-9000)",
      status: "warning",
      details: "Net salary ₹185,000 exceeds threshold. Placed hold on release and flagged for manual audit.",
    },
  ]);

  const [newRule, setNewRule] = useState<Omit<Rule, "id">>({
    name: "",
    trigger: "Employee Hired",
    criteria: "",
    actions: [],
    active: true,
  });

  const [newAction, setNewAction] = useState("");
  const [triggerRunning, setTriggerRunning] = useState(false);

  const addAction = () => {
    if (newAction.trim()) {
      setNewRule((r) => ({ ...r, actions: [...r.actions, newAction.trim()] }));
      setNewAction("");
    }
  };

  const removeAction = (idx: number) => {
    setNewRule((r) => ({ ...r, actions: r.actions.filter((_, i) => i !== idx) }));
  };

  const saveRule = () => {
    if (newRule.name.trim() && newRule.actions.length > 0) {
      setRules((prev) => [
        ...prev,
        {
          ...newRule,
          id: `rule-${Date.now()}`,
        },
      ]);
      setNewRule({
        name: "",
        trigger: "Employee Hired",
        criteria: "",
        actions: [],
        active: true,
      });
      // Append a success log
      setLogs((l) => [
        {
          timestamp: new Date().toISOString(),
          ruleName: newRule.name,
          event: "Rule Created",
          status: "success",
          details: `Workflow rule successfully registered under trigger '${newRule.trigger}'.`,
        },
        ...l,
      ]);
    }
  };

  const runSimulation = async (trigger: string) => {
    setTriggerRunning(true);
    // Add temporary loading log
    const tempLog: LogEntry = {
      timestamp: new Date().toISOString(),
      ruleName: "Engine compiler",
      event: `Triggering event: ${trigger}`,
      status: "success",
      details: "Matching active rulesets against database criteria...",
    };
    setLogs((prev) => [tempLog, ...prev]);

    await new Promise((resolve) => setTimeout(resolve, 800));

    const matchedRules = rules.filter((r) => r.active && r.trigger === trigger);

    if (matchedRules.length === 0) {
      setLogs((prev) => [
        {
          timestamp: new Date().toISOString(),
          ruleName: "Engine compiler",
          event: "Event Evaluated",
          status: "warning",
          details: `No active rules found matching trigger: ${trigger}.`,
        },
        ...prev,
      ]);
    } else {
      matchedRules.forEach((rule) => {
        setLogs((prev) => [
          {
            timestamp: new Date().toISOString(),
            ruleName: rule.name,
            event: `Rule Triggered: ${trigger}`,
            status: "success",
            details: `Actions executed: ${rule.actions.join(" ➔ ")}. Ruleset criteria verified: ${rule.criteria || "None"}.`,
          },
          ...prev,
        ]);
      });
    }
    setTriggerRunning(false);
  };

  return (
    <div className="space-y-5 max-w-[900px]">
      <div className="grid grid-cols-3 gap-4">
        <GlassCard className="p-4">
          <div className="text-[11px] font-mono tracking-wider text-faint">ACTIVE RULES</div>
          <div className="font-mono text-[26px] mt-1 text-cyan">
            {rules.filter((r) => r.active).length}/{rules.length}
          </div>
        </GlassCard>
        <GlassCard className="p-4">
          <div className="text-[11px] font-mono tracking-wider text-faint">EVALUATED ACTIONS</div>
          <div className="font-mono text-[26px] mt-1 text-mint">{logs.length}</div>
        </GlassCard>
        <GlassCard className="p-4">
          <div className="text-[11px] font-mono tracking-wider text-faint">SLA UPTIME</div>
          <div className="font-mono text-[26px] mt-1 text-violet">99.98%</div>
        </GlassCard>
      </div>

      <div className="grid md:grid-cols-2 gap-4">
        {/* Rules List */}
        <GlassCard className="p-5 space-y-4">
          <div className="flex justify-between items-center">
            <span className="font-display text-[15px] font-semibold">Rules Registry</span>
            <span className="text-[10px] font-mono text-faint">HOT-RELOADABLE</span>
          </div>

          <div className="space-y-3 max-h-[450px] overflow-y-auto pr-1">
            {rules.map((rule) => (
              <div
                key={rule.id}
                className="p-3.5 rounded-xl border border-line bg-glass/25 space-y-2 relative"
              >
                <div className="flex justify-between items-center">
                  <span className="text-[13px] font-semibold text-ink">{rule.name}</span>
                  <button
                    onClick={() =>
                      setRules((prev) =>
                        prev.map((r) => (r.id === rule.id ? { ...r, active: !r.active } : r))
                      )
                    }
                    className={`px-2 py-0.5 rounded font-mono text-[10px] uppercase border transition-colors ${
                      rule.active
                        ? "border-mint/35 bg-mint/10 text-mint"
                        : "border-line text-faint bg-glass"
                    }`}
                  >
                    {rule.active ? "Active" : "Disabled"}
                  </button>
                </div>

                <div className="grid grid-cols-2 gap-2 text-[11px] text-dim">
                  <div>
                    <span className="text-faint font-mono uppercase block">Trigger</span>
                    <span className="font-semibold">{rule.trigger}</span>
                  </div>
                  <div>
                    <span className="text-faint font-mono uppercase block">Criteria</span>
                    <span className="font-mono bg-white/5 px-1 py-0.5 rounded truncate block">
                      {rule.criteria || "—"}
                    </span>
                  </div>
                </div>

                <div>
                  <span className="text-faint font-mono text-[10px] uppercase block">Actions Pipeline</span>
                  <div className="flex flex-wrap gap-1 mt-1">
                    {rule.actions.map((act, i) => (
                      <Chip key={i} tone="cyan">
                        {act}
                      </Chip>
                    ))}
                  </div>
                </div>
              </div>
            ))}
          </div>
        </GlassCard>

        {/* Rule Builder */}
        <GlassCard className="p-5 space-y-4">
          <span className="font-display text-[15px] font-semibold block">Create Workflow Rule</span>

          <div className="space-y-3 text-[13px]">
            <label className="block space-y-1">
              <span className="text-faint font-mono text-[10.5px]">RULE NAME</span>
              <input
                placeholder="e.g. Finance Approval Escaler"
                value={newRule.name}
                onChange={(e) => setNewRule((r) => ({ ...r, name: e.target.value }))}
                className="w-full bg-transparent border border-line rounded-lg px-3 py-1.5 text-ink outline-none focus:border-cyan/40"
              />
            </label>

            <div className="grid grid-cols-2 gap-3">
              <label className="block space-y-1">
                <span className="text-faint font-mono text-[10.5px]">TRIGGER EVENT</span>
                <select
                  value={newRule.trigger}
                  onChange={(e) => setNewRule((r) => ({ ...r, trigger: e.target.value }))}
                  className="w-full bg-surface border border-line rounded-lg px-3 py-1.5 text-ink outline-none"
                >
                  <option value="Employee Hired">Employee Hired</option>
                  <option value="Payslip Approved">Payslip Approved</option>
                  <option value="Leave Pending > 48h">Leave Pending &gt; 48h</option>
                  <option value="Termination Triggered">Termination Triggered</option>
                </select>
              </label>

              <label className="block space-y-1">
                <span className="text-faint font-mono text-[10.5px]">CRITERIA (DSL/EXPR)</span>
                <input
                  placeholder="e.g. employee_code == 'EMP-0001'"
                  value={newRule.criteria}
                  onChange={(e) => setNewRule((r) => ({ ...r, criteria: e.target.value }))}
                  className="w-full bg-transparent border border-line rounded-lg px-3 py-1.5 text-ink font-mono text-[12px]"
                />
              </label>
            </div>

            <div className="space-y-1">
              <span className="text-faint font-mono text-[10.5px] block">CONSTRUCT ACTIONS</span>
              <div className="flex gap-2">
                <input
                  placeholder="e.g. Send SMS Notification"
                  value={newAction}
                  onChange={(e) => setNewAction(e.target.value)}
                  className="flex-1 bg-transparent border border-line rounded-lg px-3 py-1.5"
                  onKeyDown={(e) => e.key === "Enter" && addAction()}
                />
                <GhostButton onClick={addAction} className="px-3">
                  + Add
                </GhostButton>
              </div>
              <div className="flex flex-wrap gap-1 mt-2">
                {newRule.actions.map((act, i) => (
                  <span
                    key={i}
                    className="inline-flex items-center gap-1.5 font-mono text-[10.5px] px-2 py-0.5 bg-cyan/10 border border-cyan/20 rounded-full text-cyan"
                  >
                    {act}
                    <button
                      onClick={() => removeAction(i)}
                      className="text-rose hover:brightness-110 font-bold"
                    >
                      ×
                    </button>
                  </span>
                ))}
              </div>
            </div>

            <div className="pt-2 flex gap-2">
              <AuroraButton
                disabled={!newRule.name.trim() || newRule.actions.length === 0}
                onClick={saveRule}
                className="px-4 py-2 text-[13px]"
              >
                Create and Deploy Rule
              </AuroraButton>
            </div>
          </div>
        </GlassCard>
      </div>

      {/* Live Simulation Console */}
      <GlassCard className="p-5 space-y-4">
        <div className="flex justify-between items-center">
          <div>
            <span className="font-display text-[15px] font-semibold block">Automation Event Simulator</span>
            <span className="text-[11.5px] text-faint">
              Simulate events to watch triggers and rule executions in real time
            </span>
          </div>

          <div className="flex gap-2">
            <GhostButton
              disabled={triggerRunning}
              onClick={() => runSimulation("Employee Hired")}
              className="px-3 py-1 text-[11px]"
            >
              Simulate: Hired
            </GhostButton>
            <GhostButton
              disabled={triggerRunning}
              onClick={() => runSimulation("Payslip Approved")}
              className="px-3 py-1 text-[11px]"
            >
              Simulate: Payslip Appr.
            </GhostButton>
            <GhostButton
              disabled={triggerRunning}
              onClick={() => runSimulation("Leave Pending > 48h")}
              className="px-3 py-1 text-[11px]"
            >
              Simulate: Leave SLA
            </GhostButton>
          </div>
        </div>

        {/* Console Log Output */}
        <div className="bg-black/40 border border-line rounded-xl p-4 font-mono text-[11.5px] space-y-2.5 max-h-56 overflow-y-auto">
          {logs.map((log, i) => {
            const statusColor =
              log.status === "success"
                ? "text-mint"
                : log.status === "warning"
                ? "text-amber"
                : "text-rose";
            return (
              <div key={i} className="border-b border-white/5 pb-2 last:border-0 last:pb-0">
                <div className="flex justify-between text-faint text-[10px]">
                  <span>{new Date(log.timestamp).toLocaleTimeString()}</span>
                  <span className="text-cyan font-bold">{log.ruleName}</span>
                </div>
                <div className="flex items-center gap-1.5 mt-0.5">
                  <span className={`font-semibold ${statusColor}`}>[{log.status.toUpperCase()}]</span>
                  <span className="text-ink">{log.event}</span>
                </div>
                <p className="text-dim mt-0.5 text-[11px] leading-relaxed">{log.details}</p>
              </div>
            );
          })}
        </div>
      </GlassCard>
    </div>
  );
}
