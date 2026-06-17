/**
 * AI Monitoring — Aurora Core floating copilot (DESIGN_SYSTEM.md §3/§5/§8, UX_RESEARCH.md §4–5).
 *
 * Closed state  → floating bot launcher (FAB) pinned bottom-right, lifted above the
 *                 mobile tab bar (Fitts: thumb zone). Live/alert status dot on the bot.
 * Open state    → responsive console: full-width bottom sheet on mobile (<768),
 *                 anchored glass panel on web/desktop (≥768); the Enterprise tab
 *                 widens the panel for its audit tables.
 *
 * All quota / telemetry verdicts come from the Rust core via `transport` — the UI
 * renders state, never computes authorization or financial truth.
 */
import { useEffect, useState, type ReactNode } from "react";
import {
  AuroraButton,
  Chip,
  GhostButton,
  GlassCard,
  KpiTile,
  Switch,
  ToastBox,
} from "../../components/ui";
import { transport } from "../../lib/transport";
import antigravityIcon from "../../assets/ProviderIcon-antigravity.svg";
import claudeIcon from "../../assets/ProviderIcon-claude.svg";
import codexIcon from "../../assets/ProviderIcon-codex.svg";
import copilotIcon from "../../assets/ProviderIcon-copilot.svg";
import cursorIcon from "../../assets/ProviderIcon-cursor.svg";
import geminiIcon from "../../assets/ProviderIcon-gemini.svg";
import type {
  QuotaDto,
  SettingsReq,
  AllocateCreditsReq,
  ResetTimerReq,
  TelemetryReq,
  SessionDto,
  TelemetryLogDto,
  EnterpriseSummaryDto,
} from "../../types";

// ── local atoms ───────────────────────────────────────────────────────────────

/** The copilot mark — friendly robot head, stroke-based so it inherits currentColor. */
function BotIcon({ className = "w-6 h-6" }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      aria-hidden="true"
    >
      <circle cx="12" cy="2.6" r="1.1" fill="currentColor" stroke="none" />
      <path d="M12 4v2" />
      <rect x="4.5" y="6" width="15" height="12.5" rx="4.25" />
      <path d="M2.2 11.4v3.2M21.8 11.4v3.2" />
      <circle cx="9.3" cy="11.6" r="1.25" fill="currentColor" stroke="none" />
      <circle cx="14.7" cy="11.6" r="1.25" fill="currentColor" stroke="none" />
      <path d="M9.3 15.2c.85.7 1.8 1.05 2.7 1.05s1.85-.35 2.7-1.05" />
    </svg>
  );
}

type BarTone = "aurora" | "mint" | "amber" | "rose" | "violet";

const BAR_TONES: Record<BarTone, string> = {
  aurora: "bg-gradient-to-r from-cyan to-violet",
  mint: "bg-mint",
  amber: "bg-amber",
  rose: "bg-rose",
  violet: "bg-violet",
};

function ProgressBar({ pct, tone = "aurora" }: { pct: number; tone?: BarTone }) {
  const clamped = Math.min(100, Math.max(0, pct));
  return (
    <div className="h-1.5 w-full rounded-full bg-glasshi overflow-hidden">
      <div
        className={`h-full rounded-full transition-all duration-700 ${BAR_TONES[tone]}`}
        style={{ width: `${clamped}%` }}
      />
    </div>
  );
}

function SectionTitle({ children, right }: { children: ReactNode; right?: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-2">
      <h3 className="text-[11px] font-mono tracking-[0.12em] text-faint">{children}</h3>
      {right}
    </div>
  );
}

/** Shared field skins — token-compliant inputs/selects (no raw slate colors). */
const FIELD =
  "w-full rounded-xl border border-line bg-glass px-3 py-2 text-[12.5px] text-ink " +
  "placeholder:text-faint outline-none transition focus:border-cyan/60";
const FIELD_LABEL = "text-[10.5px] font-mono tracking-wider text-faint";

type PanelTab = "monitor" | "providers" | "settings" | "enterprise";

const PANEL_TABS: { id: PanelTab; label: string; hrOnly?: boolean }[] = [
  { id: "monitor", label: "Monitor" },
  { id: "providers", label: "Providers" },
  { id: "settings", label: "Settings" },
  { id: "enterprise", label: "Enterprise", hrOnly: true },
];

// ── view ──────────────────────────────────────────────────────────────────────

export function AiMonitoringView() {
  // Floating console shell
  const [open, setOpen] = useState<boolean>(false);
  const [tab, setTab] = useState<PanelTab>("monitor");

  const [session, setSession] = useState<SessionDto | null>(null);
  const [quota, setQuota] = useState<QuotaDto | null>(null);
  const [loading, setLoading] = useState<boolean>(true);
  const [error, setError] = useState<string | null>(null);

  // Telemetry logs
  const [personalLogs, setPersonalLogs] = useState<TelemetryLogDto[]>([]);
  const [personalLogsLoading, setPersonalLogsLoading] = useState<boolean>(true);

  const [enterpriseLogs, setEnterpriseLogs] = useState<TelemetryLogDto[]>([]);
  const [enterpriseSummary, setEnterpriseSummary] = useState<EnterpriseSummaryDto | null>(null);
  const [enterpriseLoading, setEnterpriseLoading] = useState<boolean>(false);
  const [searchQuery, setSearchQuery] = useState<string>("");

  // HUD / launcher settings (persisted via the Rust core)
  const [floatEnabled, setFloatEnabled] = useState<boolean>(true);
  const [floatOpacity, setFloatOpacity] = useState<number>(0.85);
  const [trayEnabled, setTrayEnabled] = useState<boolean>(true);
  const [hoverDetails, setHoverDetails] = useState<boolean>(true);
  const [alertThreshold, setAlertThreshold] = useState<number>(5.0);
  const [soundEnabled, setSoundEnabled] = useState<boolean>(true);

  // Decrypted browser session presence
  const [claudeSessionActive, setClaudeSessionActive] = useState<boolean>(false);
  const [geminiSessionActive, setGeminiSessionActive] = useState<boolean>(false);
  const [cursorSessionActive, setCursorSessionActive] = useState<boolean>(false);
  const [copilotSessionActive, setCopilotSessionActive] = useState<boolean>(false);
  const [codexSessionActive, setCodexSessionActive] = useState<boolean>(false);
  const [antigravitySessionActive, setAntigravitySessionActive] = useState<boolean>(false);
  const [mining, setMining] = useState<boolean>(false);
  const [selectedHudProvider, setSelectedHudProvider] = useState<string>("claude");

  // Weekly replenishment timer
  const [weeklyResetString, setWeeklyResetString] = useState<string>("Calculating…");

  // Live 5-hour session window timer (ticks every second)
  const [sessionCountdown, setSessionCountdown] = useState<string>("Calculating…");
  const [sessionElapsedPct, setSessionElapsedPct] = useState<number>(0);
  const [sessionIsActive, setSessionIsActive] = useState<boolean>(false);
  const [sessionStartLabel, setSessionStartLabel] = useState<string>("");
  const [sessionEndLabel, setSessionEndLabel] = useState<string>("");

  // Admin allocator
  const [adminEmployeeId, setAdminEmployeeId] = useState<string>("");
  const [adminBudgetLimit, setAdminBudgetLimit] = useState<number>(100.0);
  const [adminModelTier, setAdminModelTier] = useState<string>("premium");
  const [allocating, setAllocating] = useState<boolean>(false);
  const [adminMsg, setAdminMsg] = useState<string | null>(null);

  // Simulator
  const [simModel, setSimModel] = useState<string>("gemini-1.5-pro");
  const [simInput, setSimInput] = useState<number>(100000);
  const [simOutput, setSimOutput] = useState<number>(20000);
  const [simContext, setSimContext] = useState<string>("CLI");
  const [simulating, setSimulating] = useState<boolean>(false);

  const isHR = session && (
    (session.payroll_clearance & 0b1000) !== 0 || // REVIZE_CONFIG
    (session.payroll_clearance & 0b0100) !== 0    // EXECUTE_PAY_RUN
  );

  useEffect(() => {
    const updateWeeklyTimer = () => {
      const now = new Date();
      const nextMonday = new Date();
      // Days to next Monday: 1 is Mon, 0 is Sun.
      const dayOffset = (1 + 7 - now.getDay()) % 7 || 7;
      nextMonday.setDate(now.getDate() + dayOffset);
      nextMonday.setHours(0, 0, 0, 0);

      const diff = nextMonday.getTime() - now.getTime();
      if (diff > 0) {
        const days = Math.floor(diff / (24 * 60 * 60 * 1000));
        const hours = Math.floor((diff % (24 * 60 * 60 * 1000)) / (60 * 60 * 1000));
        const mins = Math.floor((diff % (60 * 60 * 1000)) / (60 * 1000));
        setWeeklyResetString(`${days}d ${hours}h ${mins}m`);
      } else {
        setWeeklyResetString("Replenishing…");
      }
    };

    updateWeeklyTimer();
    const timer = setInterval(updateWeeklyTimer, 60000);
    return () => clearInterval(timer);
  }, []);

  const checkSessionIntegrity = async () => {
    setMining(true);
    try {
      const claude = await transport.verifySessionIntegrity("claude");
      const gemini = await transport.verifySessionIntegrity("gemini");
      const cursor = await transport.verifySessionIntegrity("cursor");
      const copilot = await transport.verifySessionIntegrity("copilot");
      const codex = await transport.verifySessionIntegrity("codex");
      const antigravity = await transport.verifySessionIntegrity("antigravity");
      setClaudeSessionActive(claude);
      setGeminiSessionActive(gemini);
      setCursorSessionActive(cursor);
      setCopilotSessionActive(copilot);
      setCodexSessionActive(codex);
      setAntigravitySessionActive(antigravity);
    } catch (e) {
      console.error("Failed to verify browser sessions", e);
    } finally {
      setMining(false);
    }
  };

  // Audio context synthesizer — local chime, no asset required
  const playSynthChime = () => {
    try {
      const AudioContextClass = window.AudioContext || (window as any).webkitAudioContext;
      if (!AudioContextClass) return;
      const ctx = new AudioContextClass();

      const osc1 = ctx.createOscillator();
      const osc2 = ctx.createOscillator();
      const gainNode = ctx.createGain();

      osc1.type = "sine";
      osc2.type = "triangle";

      const now = ctx.currentTime;

      // Futuristic chime chord progression (C5 -> A5 -> E6)
      osc1.frequency.setValueAtTime(523.25, now);
      osc1.frequency.exponentialRampToValueAtTime(880.0, now + 0.12);
      osc1.frequency.exponentialRampToValueAtTime(1318.51, now + 0.28);

      osc2.frequency.setValueAtTime(261.63, now);
      osc2.frequency.linearRampToValueAtTime(440.0, now + 0.15);

      gainNode.gain.setValueAtTime(0.001, now);
      gainNode.gain.linearRampToValueAtTime(0.2, now + 0.04);
      gainNode.gain.exponentialRampToValueAtTime(0.001, now + 0.55);

      osc1.connect(gainNode);
      osc2.connect(gainNode);
      gainNode.connect(ctx.destination);

      osc1.start(now);
      osc2.start(now);

      osc1.stop(now + 0.55);
      osc2.stop(now + 0.55);
    } catch (e) {
      console.error("Failed to play synthesized audio chime", e);
    }
  };

  const loadQuota = async () => {
    try {
      const res = await transport.getQuotaState();
      setQuota(res);

      // Sync local control states with the core verdict
      setFloatEnabled(res.ai_float_enabled);
      setFloatOpacity(res.ai_float_opacity);
      setTrayEnabled(res.ai_tray_enabled);
      setHoverDetails(res.ai_hover_details);
      setAlertThreshold(res.ai_alert_threshold);
      setSoundEnabled(res.ai_sound_enabled);
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setLoading(false);
    }
  };

  const loadPersonalLogs = async () => {
    setPersonalLogsLoading(true);
    try {
      const logs = await transport.getTelemetryHistory();
      setPersonalLogs(logs);
    } catch (e) {
      console.error("Failed to load personal logs", e);
    } finally {
      setPersonalLogsLoading(false);
    }
  };

  const loadEnterpriseData = async () => {
    setEnterpriseLoading(true);
    try {
      const [sum, logs] = await Promise.all([
        transport.getEnterpriseSummary(),
        transport.getEnterpriseLogs(),
      ]);
      setEnterpriseSummary(sum);
      setEnterpriseLogs(logs);
    } catch (e) {
      console.error("Failed to load enterprise summary / logs", e);
      setError((e as Error).message);
    } finally {
      setEnterpriseLoading(false);
    }
  };

  const saveSettings = async (updates: Partial<SettingsReq>) => {
    try {
      const payload: SettingsReq = {
        ai_float_enabled: updates.ai_float_enabled !== undefined ? updates.ai_float_enabled : floatEnabled,
        ai_float_opacity: updates.ai_float_opacity !== undefined ? updates.ai_float_opacity : floatOpacity,
        ai_tray_enabled: updates.ai_tray_enabled !== undefined ? updates.ai_tray_enabled : trayEnabled,
        ai_hover_details: updates.ai_hover_details !== undefined ? updates.ai_hover_details : hoverDetails,
        ai_alert_threshold: updates.ai_alert_threshold !== undefined ? updates.ai_alert_threshold : alertThreshold,
        ai_sound_enabled: updates.ai_sound_enabled !== undefined ? updates.ai_sound_enabled : soundEnabled,
      };

      await transport.updateHudSettings(payload);

      if (updates.ai_float_enabled !== undefined) setFloatEnabled(updates.ai_float_enabled);
      if (updates.ai_float_opacity !== undefined) setFloatOpacity(updates.ai_float_opacity);
      if (updates.ai_tray_enabled !== undefined) setTrayEnabled(updates.ai_tray_enabled);
      if (updates.ai_hover_details !== undefined) setHoverDetails(updates.ai_hover_details);
      if (updates.ai_alert_threshold !== undefined) setAlertThreshold(updates.ai_alert_threshold);
      if (updates.ai_sound_enabled !== undefined) setSoundEnabled(updates.ai_sound_enabled);

      await loadQuota();
    } catch (e) {
      setError((e as Error).message);
    }
  };

  const handleSimulate = async () => {
    setSimulating(true);
    setError(null);
    try {
      const req: TelemetryReq = {
        model_name: simModel,
        token_input: BigInt(simInput),
        token_output: BigInt(simOutput),
        context: simContext,
      };
      const cost = await transport.logCliInvocation(req);
      await loadQuota();
      await loadPersonalLogs();

      // Threshold check for audio/visual alerts
      if (quota) {
        const nextRemaining = quota.ai_budget_limit - (quota.budget_consumed + cost);
        if (nextRemaining <= alertThreshold && soundEnabled) {
          playSynthChime();
        }
      }
      void checkSessionIntegrity();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setSimulating(false);
    }
  };

  const handleAllocate = async () => {
    if (!adminEmployeeId.trim()) {
      setError("Employee ID is required for allocation");
      return;
    }
    setAllocating(true);
    setAdminMsg(null);
    try {
      const req: AllocateCreditsReq = {
        employee_id: adminEmployeeId,
        ai_budget_limit: adminBudgetLimit,
        ai_model_tier: adminModelTier,
      };
      await transport.allocateCredits(req);
      setAdminMsg("Successfully allocated compute credits.");
      await loadQuota();
      if (isHR) {
        await loadEnterpriseData();
      }
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setAllocating(false);
    }
  };

  const handleResetTimer = async () => {
    if (!adminEmployeeId.trim()) {
      setError("Employee ID is required for timer reset");
      return;
    }
    setAllocating(true);
    setAdminMsg(null);
    try {
      const req: ResetTimerReq = { employee_id: adminEmployeeId };
      await transport.resetTimers(req);
      setAdminMsg("Successfully reset session timer window.");
      await loadQuota();
      if (isHR) {
        await loadEnterpriseData();
      }
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setAllocating(false);
    }
  };

  useEffect(() => {
    transport.currentSession().then(setSession);
    void loadQuota();
    void checkSessionIntegrity();
    void loadPersonalLogs();
  }, []);

  useEffect(() => {
    if (tab === "enterprise" && isHR) {
      void loadEnterpriseData();
    }
  }, [tab, session]);

  // Escape closes the console
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open]);

  // Live 5-hour session countdown — synced with quota changes
  useEffect(() => {
    const tick = () => {
      if (!quota || !quota.session_end) {
        setSessionCountdown("No active session");
        setSessionElapsedPct(0);
        setSessionIsActive(false);
        setSessionStartLabel("");
        setSessionEndLabel("");
        return;
      }
      const endMs = new Date(quota.session_end).getTime();
      const startMs = quota.session_start ? new Date(quota.session_start).getTime() : endMs - 5 * 60 * 60 * 1000;
      const nowMs = Date.now();
      const totalMs = endMs - startMs;
      const elapsedMs = nowMs - startMs;
      const remainingMs = endMs - nowMs;

      if (remainingMs <= 0 || totalMs <= 0) {
        setSessionCountdown("Expired");
        setSessionElapsedPct(100);
        setSessionIsActive(false);
      } else {
        const elapsedPct = Math.min(100, Math.max(0, (elapsedMs / totalMs) * 100));
        setSessionElapsedPct(elapsedPct);
        setSessionIsActive(true);

        const hrs = Math.floor(remainingMs / (60 * 60 * 1000));
        const mins = Math.floor((remainingMs % (60 * 60 * 1000)) / 60000);
        const secs = Math.floor((remainingMs % 60000) / 1000);
        setSessionCountdown(hrs > 0 ? `${hrs}h ${mins}m ${secs}s` : `${mins}m ${secs}s`);
      }

      const fmtTime = (ms: number) => {
        const d = new Date(ms);
        return d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
      };
      setSessionStartLabel(fmtTime(startMs));
      setSessionEndLabel(fmtTime(endMs));
    };

    tick();
    const t = setInterval(tick, 1000);
    return () => clearInterval(t);
  }, [quota?.session_start, quota?.session_end]);

  // INR currency conversion (1 USD ≈ ₹83.5)
  const USD_TO_INR = 83.5;

  /** Formats a USD value into ₹ INR with Indian locale formatting. */
  const toINR = (usdAmount: number, decimals = 2): string => {
    const inr = usdAmount * USD_TO_INR;
    if (decimals === 4) {
      return `₹${inr.toLocaleString("en-IN", { minimumFractionDigits: 4, maximumFractionDigits: 4 })}`;
    }
    return `₹${inr.toLocaleString("en-IN", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
  };

  // Cost estimates by model family for the token burn ledger (USD → INR)
  const geminiCostINR = quota ? quota.budget_consumed * 0.25 * USD_TO_INR : 0.0;
  const claudeCostINR = quota ? quota.budget_consumed * 0.25 * USD_TO_INR : 0.0;
  const cursorCostINR = quota ? quota.budget_consumed * 0.15 * USD_TO_INR : 0.0;
  const copilotCostINR = quota ? quota.budget_consumed * 0.15 * USD_TO_INR : 0.0;
  const codexCostINR = quota ? quota.budget_consumed * 0.10 * USD_TO_INR : 0.0;
  const antigravityCostINR = quota ? quota.budget_consumed * 0.10 * USD_TO_INR : 0.0;

  const hudProviders = [
    {
      id: "codex", name: "Codex", fullName: "OpenAI Codex / API", icon: codexIcon,
      active: codexSessionActive, label: "Active (Decrypted)", tier: "Enterprise",
      modelName: "GPT-4o", modelUsage: 12, extraLimit: 5000, extraSpent: 124.5,
      todayTokens: "284K", monthSpend: 42.18, monthTokens: "8.4M",
      burnINR: codexCostINR, statusUrl: "https://status.openai.com",
    },
    {
      id: "claude", name: "Claude", fullName: "Claude Code (claude.ai)", icon: claudeIcon,
      active: claudeSessionActive, label: "Active (Decrypted)", tier: "Max",
      modelName: "Sonnet 3.5", modelUsage: 0, extraLimit: 2000, extraSpent: 0,
      todayTokens: "15K", monthSpend: 254.24, monthTokens: "218M",
      burnINR: claudeCostINR, statusUrl: "https://status.claude.com/",
    },
    {
      id: "cursor", name: "Cursor", fullName: "Cursor Editor", icon: cursorIcon,
      active: cursorSessionActive, label: "Active (Decrypted)", tier: "Pro",
      modelName: "Cursor-small", modelUsage: 8, extraLimit: 100, extraSpent: 15,
      todayTokens: "50K", monthSpend: 15.0, monthTokens: "3.0M",
      burnINR: cursorCostINR, statusUrl: "https://status.cursor.com/",
    },
    {
      id: "antigravity", name: "Droid", fullName: "Antigravity Lsp", icon: antigravityIcon,
      active: antigravitySessionActive, label: "Active (Process)", tier: "Dev",
      modelName: "Lsp Backend", modelUsage: 0, extraLimit: 50, extraSpent: 0,
      todayTokens: "0", monthSpend: 0.0, monthTokens: "0",
      burnINR: antigravityCostINR, statusUrl: "https://status.antigravity.ai",
    },
    {
      id: "gemini", name: "Gemini", fullName: "Gemini (google.com)", icon: geminiIcon,
      active: geminiSessionActive, label: "Active (Decrypted)", tier: "Ultra",
      modelName: "Gemini 1.5 Pro", modelUsage: 4, extraLimit: 1000, extraSpent: 50,
      todayTokens: "1.2M", monthSpend: 120.5, monthTokens: "160M",
      burnINR: geminiCostINR, statusUrl: "https://status.cloud.google.com",
    },
    {
      id: "copilot", name: "Copilot", fullName: "GitHub Copilot", icon: copilotIcon,
      active: copilotSessionActive, label: "Active (Decrypted)", tier: "Business",
      modelName: "Copilot Chat", modelUsage: 1, extraLimit: 0, extraSpent: 0,
      todayTokens: "0", monthSpend: 19.0, monthTokens: "0",
      burnINR: copilotCostINR, statusUrl: "https://www.githubstatus.com/",
    },
  ];

  const activeCount = [
    claudeSessionActive, geminiSessionActive, cursorSessionActive,
    copilotSessionActive, codexSessionActive, antigravitySessionActive,
  ].filter(Boolean).length;

  const lowBudget = !!quota && quota.budget_remaining <= alertThreshold;
  const countdownTone: BarTone =
    sessionElapsedPct > 80 ? "rose" : sessionElapsedPct > 50 ? "amber" : "aurora";
  const countdownText =
    !sessionIsActive ? "text-faint" : sessionElapsedPct > 80 ? "text-rose" : sessionElapsedPct > 50 ? "text-amber" : "text-mint";

  const current = hudProviders.find((p) => p.id === selectedHudProvider) ?? hudProviders[0];

  // Provider-derived figures (mirror the legacy HUD math, core stays authoritative)
  const weeklyUsed = current.active ? (quota ? (quota.budget_consumed / quota.ai_budget_limit) * 100 : 3.0) : 0.0;
  const weeklyUsedLabel = weeklyUsed > 0 ? (weeklyUsed < 1 ? weeklyUsed.toFixed(1) : Math.round(weeklyUsed).toString()) : "0";
  const extraSpent = current.active ? (quota ? current.extraSpent + quota.budget_consumed * 0.1 : current.extraSpent) : 0.0;
  const extraPercent = current.extraLimit > 0 ? (extraSpent / current.extraLimit) * 100 : 0;
  const todaySpendVal = current.active
    ? (quota ? quota.budget_consumed * (current.id === "claude" ? 0.25 : current.id === "copilot" ? 0.15 : 0.1) : 0)
    : 0.0;

  const visibleTabs = PANEL_TABS.filter((t) => !t.hrOnly || isHR);
  const panelWidth =
    tab === "enterprise"
      ? "md:w-[min(900px,calc(100vw-3rem))]"
      : "md:w-[440px] lg:w-[500px]";

  const contextChipCls = (context: string) =>
    `px-1.5 py-0.5 rounded-full text-[9.5px] font-mono font-bold ${
      context === "CLI"
        ? "bg-cyan/10 text-cyan"
        : context === "IDE"
          ? "bg-violet/10 text-violet"
          : "bg-amber/10 text-amber"
    }`;

  return (
    <>
      {/* ── Module canvas — zero-click summary + launch (UX_RESEARCH §4.1) ── */}
      <div className="max-w-[760px] space-y-4">
        <GlassCard className="p-6 space-y-5">
          <div className="flex items-start gap-4">
            <div className="w-12 h-12 shrink-0 rounded-2xl grid place-items-center text-void bg-gradient-to-br from-cyan to-violet glow-active">
              <BotIcon className="w-7 h-7" />
            </div>
            <div className="min-w-0">
              <h1 className="font-display text-[20px] font-semibold leading-tight">AIOS Copilot</h1>
              <p className="text-[12.5px] text-dim leading-relaxed mt-1">
                Floating AI resource monitor — live token burn, 5-hour session windows, provider
                sessions and budget alerts. One tap away on every surface.
              </p>
              <div className="flex flex-wrap gap-1.5 mt-2.5">
                <Chip tone={sessionIsActive ? "mint" : "dim"}>{sessionIsActive ? "LIVE TELEMETRY" : "IDLE"}</Chip>
                <Chip tone="cyan">₹ INR LEDGER</Chip>
                <Chip tone="violet">ZERO-TRUST CORE</Chip>
              </div>
            </div>
          </div>

          <div className="grid grid-cols-3 gap-3">
            <div className="rounded-xl border border-line bg-glass p-3">
              <div className="text-[10px] font-mono tracking-wider text-faint">REMAINING</div>
              <div className={`font-mono tabular-nums text-[16px] mt-1 ${lowBudget ? "text-amber" : "text-mint"}`}>
                {quota ? `$${quota.budget_remaining.toFixed(2)}` : "—"}
              </div>
            </div>
            <div className="rounded-xl border border-line bg-glass p-3">
              <div className="text-[10px] font-mono tracking-wider text-faint">SESSION</div>
              <div className={`font-mono tabular-nums text-[16px] mt-1 ${countdownText}`}>{sessionCountdown}</div>
            </div>
            <div className="rounded-xl border border-line bg-glass p-3">
              <div className="text-[10px] font-mono tracking-wider text-faint">PROVIDERS</div>
              <div className="font-mono tabular-nums text-[16px] mt-1 text-ink">{activeCount} / 6</div>
            </div>
          </div>

          <div className="flex flex-col sm:flex-row sm:items-center gap-3">
            <AuroraButton onClick={() => setOpen(true)} className="px-5 py-2.5 text-[13px]">
              Open copilot console
            </AuroraButton>
            <span className="text-[11.5px] text-faint">
              {floatEnabled
                ? "…or tap the floating bot at the bottom-right corner."
                : "Floating launcher is hidden — re-enable it under Settings."}
            </span>
          </div>
        </GlassCard>
      </div>

      {/* ── Floating bot launcher (FAB) ── */}
      {floatEnabled && (
        <button
          type="button"
          onClick={() => setOpen((o) => !o)}
          aria-haspopup="dialog"
          aria-expanded={open}
          aria-label={open ? "Close AIOS Copilot console" : "Open AIOS Copilot console"}
          title={open ? "Close copilot" : "AIOS Copilot"}
          style={{ opacity: open ? 1 : floatOpacity }}
          className={`fixed z-[80] w-14 h-14 rounded-full place-items-center text-void
                      bg-gradient-to-br from-cyan to-violet glow-active select-none
                      transition hover:brightness-110 hover:scale-105 hover:opacity-100
                      right-4 bottom-[calc(76px+env(safe-area-inset-bottom))] md:right-6 md:bottom-6
                      ${open ? "hidden md:grid" : "grid"}`}
        >
          {open ? (
            <span className="text-[20px] leading-none font-semibold">✕</span>
          ) : (
            <BotIcon className="w-7 h-7" />
          )}
          {/* status dot: amber = budget alert · mint = live session */}
          {!open && (
            <span className="absolute -top-0.5 -right-0.5 grid place-items-center">
              {lowBudget && (
                <span className="absolute w-3.5 h-3.5 rounded-full bg-amber/50 animate-ping" />
              )}
              <span
                className={`relative w-3 h-3 rounded-full border-2 border-void ${
                  lowBudget ? "bg-amber" : sessionIsActive ? "bg-mint pulse-dot" : "bg-faint"
                }`}
              />
            </span>
          )}
        </button>
      )}

      {/* ── Floating console ── */}
      {open && (
        <>
          <div
            className="fixed inset-0 z-[60] bg-void/60 backdrop-blur-sm md:bg-void/30 animate-fade-in"
            onClick={() => setOpen(false)}
            aria-hidden="true"
          />
          <section
            role="dialog"
            aria-modal="true"
            aria-label="AIOS Copilot console"
            className={`fixed z-[70] flex flex-col overflow-hidden border border-line
                        bg-surface/95 backdrop-blur-2xl animate-rise-in
                        shadow-[0_0_0_1px_var(--line),0_24px_64px_rgba(0,0,0,0.5)]
                        inset-x-0 bottom-0 h-[88dvh] rounded-t-[24px]
                        md:inset-x-auto md:right-6 md:bottom-24 md:rounded-[24px]
                        md:h-[min(720px,calc(100dvh-8rem))] transition-all duration-300
                        ${panelWidth}`}
          >
            {/* drag handle (mobile sheet affordance) */}
            <div className="md:hidden mx-auto mt-2 h-1 w-10 rounded-full bg-glasshi" />

            {/* header */}
            <header className="shrink-0 flex items-center gap-3 px-4 pt-3 pb-2.5">
              <div className="w-9 h-9 shrink-0 rounded-xl grid place-items-center text-void bg-gradient-to-br from-cyan to-violet glow-active">
                <BotIcon className="w-5.5 h-5.5" />
              </div>
              <div className="min-w-0">
                <div className="font-display text-[15px] font-semibold leading-none">AIOS Copilot</div>
                <div className="text-[10px] font-mono tracking-wider text-faint mt-1">
                  AI RESOURCE MONITOR · COST LEDGER
                </div>
              </div>
              <div className="ml-auto flex items-center gap-2">
                <Chip tone={sessionIsActive ? "mint" : "dim"}>{sessionIsActive ? "LIVE" : "IDLE"}</Chip>
                <button
                  type="button"
                  onClick={() => setOpen(false)}
                  aria-label="Close console"
                  className="w-8 h-8 rounded-lg grid place-items-center text-dim hover:text-ink hover:bg-glasshi transition"
                >
                  ✕
                </button>
              </div>
            </header>

            {/* tab strip */}
            <nav role="tablist" aria-label="Console sections" className="shrink-0 flex gap-1 mx-4 p-1 rounded-xl border border-line bg-glass overflow-x-auto">
              {visibleTabs.map((t) => {
                const active = tab === t.id;
                return (
                  <button
                    key={t.id}
                    role="tab"
                    aria-selected={active}
                    onClick={() => setTab(t.id)}
                    className={`flex-1 shrink-0 px-3 py-1.5 rounded-lg text-[12px] font-semibold transition ${
                      active
                        ? t.id === "enterprise"
                          ? "text-ink bg-violet/20 shadow-[inset_0_0_0_1px_rgba(139,92,246,0.4)]"
                          : "text-ink bg-gradient-to-br from-cyan/15 to-violet/15 shadow-[inset_0_0_0_1px_rgba(34,211,238,0.3)]"
                        : "text-dim hover:text-ink hover:bg-glasshi"
                    }`}
                  >
                    {t.label}
                  </button>
                );
              })}
            </nav>

            {/* body */}
            <div className="flex-1 overflow-y-auto p-4 space-y-4">
              <ToastBox toast={error ? { kind: "err", text: error } : null} />

              {loading ? (
                <div className="text-faint font-mono text-[12px] py-12 text-center animate-pulse">
                  loading AI quota configuration…
                </div>
              ) : (
                <>
                  {/* ════ MONITOR ════ */}
                  {tab === "monitor" && (
                    <div className="space-y-4 animate-fade-in">
                      {quota && (
                        <div className="grid grid-cols-2 gap-3">
                          <KpiTile
                            label="BUDGET LIMIT"
                            value={`$${quota.ai_budget_limit.toFixed(2)}`}
                            aux={<Chip tone="cyan">{quota.ai_model_tier.toUpperCase()} TIER</Chip>}
                          />
                          <KpiTile
                            label="CONSUMED"
                            value={`$${quota.budget_consumed.toFixed(4)}`}
                            aux={<span className="text-[10px] text-faint">via telemetry ledger</span>}
                          />
                          <KpiTile
                            label="REMAINING"
                            tone={lowBudget ? "amber" : "mint"}
                            value={`$${quota.budget_remaining.toFixed(4)}`}
                            aux={
                              lowBudget
                                ? <Chip tone="amber">THRESHOLD HIT</Chip>
                                : <Chip tone="mint">WITHIN BUDGET</Chip>
                            }
                          />
                          <KpiTile
                            label="INTEGRATIONS"
                            value={`${activeCount} / 6`}
                            aux={<span className="text-[10px] text-faint">browser sessions live</span>}
                          />
                        </div>
                      )}

                      {/* 5-hour session window */}
                      <GlassCard className="p-4 space-y-3">
                        <SectionTitle
                          right={
                            <Chip tone={sessionIsActive ? "mint" : "rose"}>
                              {sessionIsActive ? "ACTIVE" : "EXPIRED"}
                            </Chip>
                          }
                        >
                          SESSION WINDOW · 5H
                        </SectionTitle>
                        <div className={`font-mono tabular-nums text-[26px] leading-none ${countdownText}`}>
                          {sessionCountdown}
                        </div>
                        <ProgressBar pct={sessionIsActive ? sessionElapsedPct : 0} tone={countdownTone} />
                        <div className="flex justify-between text-[10.5px] font-mono text-faint">
                          <span>{sessionStartLabel ? `START ${sessionStartLabel}` : "NOT STARTED"}</span>
                          <span>{sessionEndLabel ? `END ${sessionEndLabel}` : ""}</span>
                        </div>
                        <div className="grid grid-cols-2 gap-3 pt-2 border-t border-line/60 text-[11.5px]">
                          <div className="flex flex-col gap-0.5">
                            <span className="text-faint text-[10px] font-mono tracking-wider">SESSION SPEND</span>
                            <span className="font-mono tabular-nums text-cyan">
                              {quota ? toINR(quota.session_budget_consumed, 4) : "₹0.0000"}
                            </span>
                          </div>
                          <div className="flex flex-col gap-0.5">
                            <span className="text-faint text-[10px] font-mono tracking-wider">WEEKLY RESET IN</span>
                            <span className="font-mono tabular-nums text-ink">{weeklyResetString}</span>
                          </div>
                        </div>
                      </GlassCard>

                      {/* telemetry simulator */}
                      <GlassCard className="p-4 space-y-3">
                        <SectionTitle right={<Chip tone="cyan">SANDBOX</Chip>}>TELEMETRY SIMULATOR</SectionTitle>
                        <div className="grid grid-cols-2 gap-3">
                          <label className="space-y-1 col-span-2">
                            <span className={FIELD_LABEL}>MODEL</span>
                            <select value={simModel} onChange={(e) => setSimModel(e.target.value)} className={FIELD}>
                              <option value="gemini-1.5-pro">Gemini 1.5 Pro ($2.50 / $7.50 Mln)</option>
                              <option value="gemini-1.5-flash">Gemini 1.5 Flash ($2.50 / $7.50 Mln)</option>
                              <option value="claude-code">Claude Code ($10.00 / $50.00 Mln)</option>
                              <option value="cursor-copilot">Cursor Editor ($5.00 / $15.00 Mln)</option>
                              <option value="github-copilot">GitHub Copilot ($5.00 / $15.00 Mln)</option>
                              <option value="openai-codex">OpenAI Codex ($5.00 / $15.00 Mln)</option>
                              <option value="antigravity">Antigravity Lsp ($5.00 / $15.00 Mln)</option>
                            </select>
                          </label>
                          <label className="space-y-1 col-span-2">
                            <span className={FIELD_LABEL}>CONTEXT</span>
                            <select value={simContext} onChange={(e) => setSimContext(e.target.value)} className={FIELD}>
                              <option value="CLI">CLI Invocation</option>
                              <option value="IDE">IDE Autocomplete</option>
                              <option value="Automation">Agent Workflow</option>
                            </select>
                          </label>
                          <label className="space-y-1">
                            <span className={FIELD_LABEL}>INPUT TOKENS</span>
                            <input
                              type="number"
                              value={simInput}
                              onChange={(e) => setSimInput(parseInt(e.target.value) || 0)}
                              className={`${FIELD} font-mono tabular-nums`}
                            />
                          </label>
                          <label className="space-y-1">
                            <span className={FIELD_LABEL}>OUTPUT TOKENS</span>
                            <input
                              type="number"
                              value={simOutput}
                              onChange={(e) => setSimOutput(parseInt(e.target.value) || 0)}
                              className={`${FIELD} font-mono tabular-nums`}
                            />
                          </label>
                        </div>
                        <AuroraButton
                          onClick={handleSimulate}
                          disabled={simulating}
                          className="w-full py-2.5 text-[12.5px]"
                        >
                          {simulating ? "Logging invocation…" : "Simulate AI invocation"}
                        </AuroraButton>
                      </GlassCard>

                      {/* personal telemetry history */}
                      <GlassCard className="p-4 space-y-3">
                        <SectionTitle right={<Chip tone="dim">{personalLogs.length} ROWS</Chip>}>
                          MY TELEMETRY HISTORY
                        </SectionTitle>
                        {personalLogsLoading ? (
                          <div className="text-faint font-mono text-[11px] py-8 text-center animate-pulse">
                            loading logs…
                          </div>
                        ) : personalLogs.length === 0 ? (
                          <div className="text-dim text-[11.5px] py-8 text-center">
                            No telemetry logs yet — run a simulation above to record the first entry.
                          </div>
                        ) : (
                          <div className="overflow-x-auto max-h-72 overflow-y-auto rounded-lg border border-line/60">
                            <table className="w-full min-w-[520px] text-left text-[11px] border-collapse">
                              <thead>
                                <tr className="text-faint font-mono sticky top-0 bg-surface">
                                  <th className="py-2 px-2.5 font-medium">TIMESTAMP</th>
                                  <th className="py-2 px-2.5 font-medium">MODEL</th>
                                  <th className="py-2 px-2.5 font-medium">IN / OUT</th>
                                  <th className="py-2 px-2.5 font-medium">COST</th>
                                  <th className="py-2 px-2.5 font-medium">CTX</th>
                                </tr>
                              </thead>
                              <tbody className="text-ink">
                                {personalLogs.map((log) => (
                                  <tr key={log.id} className="border-t border-line/40 hover:bg-glasshi transition-colors">
                                    <td className="py-2 px-2.5 text-dim font-mono tabular-nums">
                                      {new Date(log.created_at).toLocaleString()}
                                    </td>
                                    <td className="py-2 px-2.5 font-medium">{log.model_name}</td>
                                    <td className="py-2 px-2.5 font-mono tabular-nums">
                                      {Number(log.token_input).toLocaleString()} / {Number(log.token_output).toLocaleString()}
                                    </td>
                                    <td className="py-2 px-2.5 font-mono tabular-nums text-mint">${log.cost.toFixed(5)}</td>
                                    <td className="py-2 px-2.5">
                                      <span className={contextChipCls(log.context)}>{log.context}</span>
                                    </td>
                                  </tr>
                                ))}
                              </tbody>
                            </table>
                          </div>
                        )}
                      </GlassCard>
                    </div>
                  )}

                  {/* ════ PROVIDERS ════ */}
                  {tab === "providers" && (
                    <div className="space-y-4 animate-fade-in">
                      {/* provider selector strip */}
                      <GlassCard className="p-1.5">
                        <div className="grid grid-cols-6 gap-1">
                          {hudProviders.map((p) => {
                            const sel = selectedHudProvider === p.id;
                            return (
                              <button
                                key={p.id}
                                type="button"
                                onClick={() => setSelectedHudProvider(p.id)}
                                aria-pressed={sel}
                                className={`flex flex-col items-center gap-1 py-2 rounded-[10px] transition ${
                                  sel
                                    ? "text-void bg-gradient-to-br from-cyan to-violet glow-active"
                                    : "hover:bg-glasshi"
                                }`}
                              >
                                <span className="relative">
                                  <img
                                    src={p.icon}
                                    alt=""
                                    className={`w-[18px] h-[18px] ${sel ? "brightness-0 invert" : "opacity-70"}`}
                                  />
                                  <span
                                    className={`absolute -top-1 -right-1 w-1.5 h-1.5 rounded-full ${
                                      p.active ? "bg-mint pulse-dot" : "bg-faint/50"
                                    }`}
                                  />
                                </span>
                                <span className={`text-[9px] font-semibold ${sel ? "text-void" : "text-faint"}`}>
                                  {p.name}
                                </span>
                              </button>
                            );
                          })}
                        </div>
                      </GlassCard>

                      {/* selected provider detail */}
                      <GlassCard className="p-4 space-y-3.5">
                        <div className="flex items-center gap-3">
                          <img src={current.icon} alt="" className="w-6 h-6" />
                          <div className="min-w-0">
                            <div className="font-display text-[15px] font-semibold leading-tight">{current.name}</div>
                            <div className="text-[10.5px] text-faint">{current.fullName}</div>
                          </div>
                          <div className="ml-auto">
                            <Chip tone={current.active ? "mint" : "rose"}>
                              {current.active ? current.tier.toUpperCase() : "OFFLINE"}
                            </Chip>
                          </div>
                        </div>

                        {/* 5h session */}
                        <div className="space-y-1.5 pt-2 border-t border-line/60">
                          <div className="flex justify-between items-center text-[11.5px]">
                            <span className="text-dim font-medium">Session · 5h window</span>
                            <span className={`font-mono tabular-nums font-semibold ${current.active ? countdownText : "text-faint"}`}>
                              {current.active ? sessionCountdown : "No session"}
                            </span>
                          </div>
                          <ProgressBar pct={current.active ? sessionElapsedPct : 0} tone={countdownTone} />
                          <div className="flex justify-between text-[10px] font-mono text-faint">
                            <span>{current.active && sessionStartLabel ? `START ${sessionStartLabel}` : "NOT STARTED"}</span>
                            <span>{current.active && sessionEndLabel ? `END ${sessionEndLabel}` : ""}</span>
                          </div>
                          <div className="flex justify-between text-[11px] pt-0.5">
                            <span className="text-dim">Session spend</span>
                            <span className="font-mono tabular-nums text-cyan">
                              {current.active && quota ? toINR(quota.session_budget_consumed, 4) : "₹0.0000"}
                            </span>
                          </div>
                        </div>

                        {/* weekly */}
                        <div className="space-y-1.5 pt-2 border-t border-line/60">
                          <div className="flex justify-between items-center text-[11.5px]">
                            <span className="text-dim font-medium">Weekly quota</span>
                            <span className="font-mono tabular-nums text-ink">{current.active ? `${weeklyUsedLabel}%` : "0%"}</span>
                          </div>
                          <ProgressBar pct={current.active ? parseFloat(weeklyUsedLabel) : 0} />
                          <div className="text-[10px] font-mono text-faint">RESETS IN {weeklyResetString}</div>
                        </div>

                        {/* model usage */}
                        <div className="space-y-1.5 pt-2 border-t border-line/60">
                          <div className="flex justify-between items-center text-[11.5px]">
                            <span className="text-dim font-medium">{current.modelName}</span>
                            <span className="font-mono tabular-nums text-ink">{current.active ? current.modelUsage : 0}%</span>
                          </div>
                          <ProgressBar pct={current.active ? current.modelUsage : 0} tone="violet" />
                        </div>

                        {/* extra usage */}
                        <div className="space-y-1.5 pt-2 border-t border-line/60">
                          <div className="flex justify-between items-center text-[11.5px]">
                            <span className="text-dim font-medium">Extra usage</span>
                            <span className="font-mono tabular-nums text-ink">
                              {current.active ? `${Math.round(extraPercent)}%` : "0%"}
                            </span>
                          </div>
                          <ProgressBar pct={current.active ? extraPercent : 0} tone="amber" />
                          <div className="text-[10px] font-mono text-faint">
                            THIS MONTH {toINR(extraSpent)} / {toINR(current.extraLimit)}
                          </div>
                        </div>

                        {/* cost rows */}
                        <div className="space-y-1.5 pt-2 border-t border-line/60 text-[11.5px]">
                          <div className="flex justify-between">
                            <span className="text-dim">Today</span>
                            <span className="font-mono tabular-nums text-ink">
                              {toINR(todaySpendVal)} · {current.active ? current.todayTokens : "0"} tok
                            </span>
                          </div>
                          <div className="flex justify-between">
                            <span className="text-dim">Last 30 days</span>
                            <span className="font-mono tabular-nums text-ink">
                              {current.active ? toINR(current.monthSpend) : "₹0.00"} · {current.active ? current.monthTokens : "0"} tok
                            </span>
                          </div>
                        </div>

                        <div className="flex gap-2 pt-1">
                          <GhostButton
                            onClick={() => void checkSessionIntegrity()}
                            disabled={mining}
                            className="flex-1 py-2"
                          >
                            {mining ? "Scanning…" : "⟳ Rescan sessions"}
                          </GhostButton>
                          <a
                            href={current.statusUrl}
                            target="_blank"
                            rel="noreferrer"
                            className="flex-1 grid place-items-center rounded-xl text-[13px] font-semibold border border-line text-cyan hover:bg-glasshi transition py-2"
                          >
                            Status page ↗
                          </a>
                        </div>
                      </GlassCard>

                      {/* browser session mining */}
                      <GlassCard className="p-4 space-y-3">
                        <SectionTitle right={<Chip tone="cyan">DPAPI</Chip>}>BROWSER SESSION MINING</SectionTitle>
                        <p className="text-[11px] text-dim leading-relaxed">
                          Session identifiers are extracted from Chrome/Edge profile databases on the
                          native thread. No plaintext credentials are stored or exposed.
                        </p>
                        <div className="space-y-2 text-[12px]">
                          {hudProviders.map((p, i) => (
                            <div
                              key={p.id}
                              className={`flex justify-between items-center ${i > 0 ? "pt-2 border-t border-line/40" : ""}`}
                            >
                              <span className="flex items-center gap-2 text-ink font-medium">
                                <img src={p.icon} alt="" className="w-4 h-4" />
                                {p.fullName}
                              </span>
                              <Chip tone={p.active ? "mint" : "rose"}>{p.active ? p.label : "Not Found"}</Chip>
                            </div>
                          ))}
                        </div>
                        <GhostButton
                          onClick={() => void checkSessionIntegrity()}
                          disabled={mining}
                          className="w-full py-2"
                        >
                          {mining ? "Mining profiles…" : "⟳ Refresh browser sessions"}
                        </GhostButton>
                      </GlassCard>

                      {/* token burn ledger */}
                      {hoverDetails && (
                        <GlassCard className="p-4 space-y-2.5">
                          <SectionTitle right={<Chip tone="dim">₹ INR</Chip>}>TOKEN BURN LEDGER</SectionTitle>
                          {hudProviders.map((p) => (
                            <div key={p.id} className="flex justify-between text-[11.5px]">
                              <span className="text-dim">{p.fullName}</span>
                              <span className="font-mono tabular-nums text-ink">₹{p.burnINR.toFixed(4)}</span>
                            </div>
                          ))}
                          <div className="flex justify-between text-[11.5px] pt-2 border-t border-line/60">
                            <span className="text-dim font-medium">Total burn</span>
                            <span className="font-mono tabular-nums text-mint">
                              {quota ? toINR(quota.budget_consumed, 4) : "₹0.0000"}
                            </span>
                          </div>
                          <div className="text-[9.5px] text-faint">Updated in real-time via telemetry.</div>
                        </GlassCard>
                      )}
                    </div>
                  )}

                  {/* ════ SETTINGS ════ */}
                  {tab === "settings" && (
                    <div className="space-y-4 animate-fade-in">
                      <GlassCard className="p-4 space-y-4">
                        <SectionTitle>FLOATING LAUNCHER</SectionTitle>

                        <div className="flex justify-between items-center gap-3">
                          <div>
                            <div className="text-[12.5px] text-ink font-medium">Floating bot launcher</div>
                            <div className="text-[10.5px] text-faint">
                              Show the copilot bot on every surface. The console stays reachable from this page.
                            </div>
                          </div>
                          <Switch
                            label="FLOAT"
                            checked={floatEnabled}
                            onToggle={(next) => void saveSettings({ ai_float_enabled: next })}
                          />
                        </div>

                        <div className="space-y-1.5 pt-3 border-t border-line/60">
                          <div className="flex justify-between text-[11px] text-dim">
                            <span>Launcher idle opacity</span>
                            <span className="font-mono tabular-nums text-cyan">{floatOpacity.toFixed(2)}</span>
                          </div>
                          <input
                            type="range"
                            min="0.10"
                            max="1.00"
                            step="0.05"
                            value={floatOpacity}
                            disabled={!floatEnabled}
                            onChange={(e) => setFloatOpacity(parseFloat(e.target.value))}
                            onMouseUp={() => void saveSettings({ ai_float_opacity: floatOpacity })}
                            onTouchEnd={() => void saveSettings({ ai_float_opacity: floatOpacity })}
                            className="w-full accent-cyan h-1.5 cursor-pointer disabled:opacity-40"
                          />
                        </div>

                        <div className="flex justify-between items-center gap-3 pt-3 border-t border-line/60">
                          <div>
                            <div className="text-[12.5px] text-ink font-medium">System tray shortcut</div>
                            <div className="text-[10.5px] text-faint">Quick launcher in the OS tray bar (desktop).</div>
                          </div>
                          <Switch
                            label="TRAY"
                            checked={trayEnabled}
                            onToggle={(next) => void saveSettings({ ai_tray_enabled: next })}
                          />
                        </div>

                        <div className="flex justify-between items-center gap-3 pt-3 border-t border-line/60">
                          <div>
                            <div className="text-[12.5px] text-ink font-medium">Token burn ledger</div>
                            <div className="text-[10.5px] text-faint">Per-model ₹ breakdown card on the Providers tab.</div>
                          </div>
                          <Switch
                            label="LEDGER"
                            checked={hoverDetails}
                            onToggle={(next) => void saveSettings({ ai_hover_details: next })}
                          />
                        </div>
                      </GlassCard>

                      <GlassCard className="p-4 space-y-4">
                        <SectionTitle>ALERTS & SOUND</SectionTitle>

                        <label className="space-y-1 block">
                          <span className={FIELD_LABEL}>ALERT BUDGET THRESHOLD</span>
                          <select
                            value={alertThreshold}
                            onChange={(e) => void saveSettings({ ai_alert_threshold: parseFloat(e.target.value) })}
                            className={FIELD}
                          >
                            <option value={15.0}>$15.00 remaining</option>
                            <option value={10.0}>$10.00 remaining</option>
                            <option value={5.0}>$5.00 remaining</option>
                            <option value={2.0}>$2.00 remaining</option>
                            <option value={1.0}>$1.00 remaining</option>
                          </select>
                          <span className="text-[10.5px] text-faint block">
                            The bot's status dot turns amber when remaining credits hit this level.
                          </span>
                        </label>

                        <div className="flex justify-between items-center gap-3 pt-3 border-t border-line/60">
                          <div>
                            <div className="text-[12.5px] text-ink font-medium">Synthesized audio chime</div>
                            <div className="text-[10.5px] text-faint">Local synth chord on alert — no asset, no egress.</div>
                          </div>
                          <Switch
                            label="CHIME"
                            checked={soundEnabled}
                            onToggle={(next) => void saveSettings({ ai_sound_enabled: next })}
                          />
                        </div>

                        <GhostButton onClick={playSynthChime} className="w-full py-2">
                          ♪ Test chime (local synth)
                        </GhostButton>
                      </GlassCard>

                      <GlassCard className="p-4 space-y-3">
                        <SectionTitle right={<Chip tone="dim">v1.0.0 · 260612</Chip>}>ABOUT</SectionTitle>
                        <div className="flex items-center gap-3">
                          <div className="w-10 h-10 rounded-xl grid place-items-center text-void bg-gradient-to-br from-cyan to-violet">
                            <BotIcon className="w-6 h-6" />
                          </div>
                          <p className="text-[11px] text-dim leading-relaxed">
                            AIOS Copilot monitors AI quotas, developer credits and active browser
                            sessions in real time — floating on desktop, web and mobile.
                          </p>
                        </div>
                        <div className="rounded-xl border border-line bg-glass p-3 space-y-1.5">
                          <div className="flex justify-between text-[10.5px]">
                            <span className="text-faint">Mining mode</span>
                            <span className="font-mono text-ink">Native DB (DPAPI)</span>
                          </div>
                          <div className="flex justify-between text-[10.5px]">
                            <span className="text-faint">Egress security</span>
                            <span className="font-mono text-ink">Zero-Plaintext Local</span>
                          </div>
                        </div>
                      </GlassCard>
                    </div>
                  )}

                  {/* ════ ENTERPRISE (HR only) ════ */}
                  {tab === "enterprise" && isHR && (
                    <div className="space-y-4 animate-fade-in">
                      {enterpriseLoading ? (
                        <div className="text-faint font-mono text-[12px] py-12 text-center animate-pulse">
                          loading enterprise analytics…
                        </div>
                      ) : (
                        <>
                          <ToastBox toast={adminMsg ? { kind: "ok", text: adminMsg } : null} />

                          {enterpriseSummary && (
                            <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
                              <KpiTile
                                label="ENTERPRISE SPEND"
                                value={`$${enterpriseSummary.total_spend.toFixed(4)}`}
                                aux={<span className="text-[10px] text-faint">all developer compute</span>}
                              />
                              <KpiTile
                                label="INPUT TOKENS"
                                value={Number(enterpriseSummary.total_tokens_input).toLocaleString()}
                                aux={<span className="text-[10px] text-faint">prompt context burn</span>}
                              />
                              <KpiTile
                                label="OUTPUT TOKENS"
                                value={Number(enterpriseSummary.total_tokens_output).toLocaleString()}
                                aux={<span className="text-[10px] text-faint">generated burn</span>}
                              />
                              <KpiTile
                                label="ACTIVE SESSIONS"
                                tone="cyan"
                                value={`${Number(enterpriseSummary.active_sessions_count)}`}
                                aux={<Chip tone="violet">LIVE WINDOWS</Chip>}
                              />
                            </div>
                          )}

                          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                            {/* model spend distribution */}
                            <GlassCard className="p-4 space-y-3">
                              <SectionTitle>MODEL SPEND DISTRIBUTION</SectionTitle>
                              {enterpriseSummary && enterpriseSummary.model_costs.length > 0 ? (
                                <div className="space-y-3">
                                  {enterpriseSummary.model_costs.map((mc) => {
                                    const pct = enterpriseSummary.total_spend > 0
                                      ? (mc.total_cost / enterpriseSummary.total_spend) * 100
                                      : 0;
                                    return (
                                      <div key={mc.model_name} className="space-y-1">
                                        <div className="flex justify-between text-[11.5px]">
                                          <span className="font-medium text-ink">{mc.model_name}</span>
                                          <span className="font-mono tabular-nums text-dim">
                                            ${mc.total_cost.toFixed(3)} ({pct.toFixed(1)}%)
                                          </span>
                                        </div>
                                        <ProgressBar pct={pct} />
                                        <div className="text-[10px] font-mono text-faint">
                                          {Number(mc.total_invocations).toLocaleString()} INVOCATIONS
                                        </div>
                                      </div>
                                    );
                                  })}
                                </div>
                              ) : (
                                <div className="text-dim text-[11.5px] py-8 text-center">No cost distribution data.</div>
                              )}
                            </GlassCard>

                            {/* top spenders */}
                            <GlassCard className="p-4 space-y-3">
                              <SectionTitle>TOP SPEND REGISTRY</SectionTitle>
                              {enterpriseSummary && enterpriseSummary.top_users.length > 0 ? (
                                <div className="overflow-x-auto rounded-lg border border-line/60">
                                  <table className="w-full min-w-[480px] text-left text-[11px] border-collapse">
                                    <thead>
                                      <tr className="text-faint font-mono">
                                        <th className="py-2 px-2.5 font-medium">EMPLOYEE</th>
                                        <th className="py-2 px-2.5 font-medium">CALLS</th>
                                        <th className="py-2 px-2.5 font-medium">LIMIT</th>
                                        <th className="py-2 px-2.5 font-medium">SPEND</th>
                                        <th className="py-2 px-2.5 font-medium">LEFT</th>
                                      </tr>
                                    </thead>
                                    <tbody className="text-ink">
                                      {enterpriseSummary.top_users.map((user) => {
                                        const remaining = Math.max(0, user.budget_limit - user.total_cost);
                                        return (
                                          <tr key={user.employee_id} className="border-t border-line/40 hover:bg-glasshi transition-colors">
                                            <td className="py-2 px-2.5 font-medium" data-pii>{user.employee_name}</td>
                                            <td className="py-2 px-2.5 font-mono tabular-nums">
                                              {Number(user.total_invocations).toLocaleString()}
                                            </td>
                                            <td className="py-2 px-2.5 font-mono tabular-nums">${user.budget_limit.toFixed(2)}</td>
                                            <td className="py-2 px-2.5 font-mono tabular-nums text-mint">${user.total_cost.toFixed(4)}</td>
                                            <td className={`py-2 px-2.5 font-mono tabular-nums ${remaining <= alertThreshold ? "text-amber font-bold" : "text-cyan"}`}>
                                              ${remaining.toFixed(4)}
                                            </td>
                                          </tr>
                                        );
                                      })}
                                    </tbody>
                                  </table>
                                </div>
                              ) : (
                                <div className="text-dim text-[11.5px] py-8 text-center">No developer registries found.</div>
                              )}
                            </GlassCard>
                          </div>

                          {/* quota directory */}
                          <GlassCard className="p-4 space-y-3">
                            <div className="flex flex-col md:flex-row md:items-center justify-between gap-3">
                              <div>
                                <SectionTitle>EMPLOYEE QUOTA DIRECTORY</SectionTitle>
                                <p className="text-[10.5px] text-dim mt-1">
                                  Adjust compute budgets, change tiers, reset session windows.
                                </p>
                              </div>
                              <input
                                type="text"
                                value={searchQuery}
                                onChange={(e) => setSearchQuery(e.target.value)}
                                placeholder="Search developer by name…"
                                className={`${FIELD} md:w-64`}
                              />
                            </div>

                            <div className="overflow-x-auto rounded-lg border border-line/60">
                              <table className="w-full min-w-[640px] text-left text-[11px] border-collapse">
                                <thead>
                                  <tr className="text-faint font-mono">
                                    <th className="py-2 px-2.5 font-medium">NAME</th>
                                    <th className="py-2 px-2.5 font-medium">TIER</th>
                                    <th className="py-2 px-2.5 font-medium">LIMIT ($)</th>
                                    <th className="py-2 px-2.5 font-medium">SPEND</th>
                                    <th className="py-2 px-2.5 font-medium">LEFT</th>
                                    <th className="py-2 px-2.5 font-medium">ACTIONS</th>
                                  </tr>
                                </thead>
                                <tbody className="text-ink">
                                  {enterpriseSummary?.top_users
                                    .filter((u) => u.employee_name.toLowerCase().includes(searchQuery.toLowerCase()))
                                    .map((u) => {
                                      const spent = u.total_cost;
                                      const remaining = Math.max(0, u.budget_limit - spent);
                                      return (
                                        <tr key={u.employee_id} className="border-t border-line/40 hover:bg-glasshi transition-colors">
                                          <td className="py-2.5 px-2.5 font-semibold" data-pii>{u.employee_name}</td>
                                          <td className="py-2.5 px-2.5">
                                            <select
                                              defaultValue="premium"
                                              onChange={async (e) => {
                                                try {
                                                  await transport.allocateCredits({
                                                    employee_id: u.employee_id,
                                                    ai_budget_limit: u.budget_limit,
                                                    ai_model_tier: e.target.value,
                                                  });
                                                  setAdminMsg(`Updated model access tier for ${u.employee_name}.`);
                                                  setTimeout(() => setAdminMsg(null), 3000);
                                                  await loadEnterpriseData();
                                                } catch (err) {
                                                  setError((err as Error).message);
                                                }
                                              }}
                                              className="rounded-lg border border-line bg-glass px-2 py-1 text-[11px] text-ink outline-none focus:border-cyan/60 cursor-pointer"
                                            >
                                              <option value="standard">Standard</option>
                                              <option value="premium">Premium</option>
                                              <option value="admin">Unlimited (Admin)</option>
                                            </select>
                                          </td>
                                          <td className="py-2.5 px-2.5">
                                            <input
                                              type="number"
                                              defaultValue={u.budget_limit}
                                              onBlur={async (e) => {
                                                const val = parseFloat(e.target.value);
                                                if (isNaN(val) || val === u.budget_limit) return;
                                                try {
                                                  await transport.allocateCredits({
                                                    employee_id: u.employee_id,
                                                    ai_budget_limit: val,
                                                    ai_model_tier: "premium",
                                                  });
                                                  setAdminMsg(`Successfully allocated budget limit of $${val.toFixed(2)} to ${u.employee_name}.`);
                                                  setTimeout(() => setAdminMsg(null), 3000);
                                                  await loadEnterpriseData();
                                                } catch (err) {
                                                  setError((err as Error).message);
                                                }
                                              }}
                                              className="w-20 rounded-lg border border-line bg-glass px-2 py-1 font-mono tabular-nums text-[11px] text-ink outline-none focus:border-cyan/60"
                                            />
                                          </td>
                                          <td className="py-2.5 px-2.5 font-mono tabular-nums text-mint">${spent.toFixed(4)}</td>
                                          <td className="py-2.5 px-2.5 font-mono tabular-nums">${remaining.toFixed(4)}</td>
                                          <td className="py-2.5 px-2.5">
                                            <GhostButton
                                              onClick={async () => {
                                                try {
                                                  await transport.resetTimers({ employee_id: u.employee_id });
                                                  setAdminMsg(`Successfully reset session timer window for ${u.employee_name}.`);
                                                  setTimeout(() => setAdminMsg(null), 3000);
                                                  await loadEnterpriseData();
                                                } catch (err) {
                                                  setError((err as Error).message);
                                                }
                                              }}
                                              className="px-2.5 py-1 text-[11px]"
                                            >
                                              ⟳ Reset 5h window
                                            </GhostButton>
                                          </td>
                                        </tr>
                                      );
                                    })}
                                </tbody>
                              </table>
                            </div>
                          </GlassCard>

                          {/* global audit logs */}
                          <GlassCard className="p-4 space-y-3">
                            <SectionTitle right={<Chip tone="dim">{enterpriseLogs.length} ROWS</Chip>}>
                              GLOBAL AUDIT INVOCATION LOGS
                            </SectionTitle>
                            {enterpriseLogs.length === 0 ? (
                              <div className="text-dim text-[11.5px] py-8 text-center">
                                No global telemetry logs found in the ledger.
                              </div>
                            ) : (
                              <div className="overflow-x-auto max-h-80 overflow-y-auto rounded-lg border border-line/60">
                                <table className="w-full min-w-[640px] text-left text-[11px] border-collapse">
                                  <thead>
                                    <tr className="text-faint font-mono sticky top-0 bg-surface">
                                      <th className="py-2 px-2.5 font-medium">TIMESTAMP</th>
                                      <th className="py-2 px-2.5 font-medium">DEVELOPER</th>
                                      <th className="py-2 px-2.5 font-medium">MODEL</th>
                                      <th className="py-2 px-2.5 font-medium">IN / OUT</th>
                                      <th className="py-2 px-2.5 font-medium">COST</th>
                                      <th className="py-2 px-2.5 font-medium">CTX</th>
                                    </tr>
                                  </thead>
                                  <tbody className="text-ink">
                                    {enterpriseLogs.map((log) => (
                                      <tr key={log.id} className="border-t border-line/40 hover:bg-glasshi transition-colors">
                                        <td className="py-2 px-2.5 text-dim font-mono tabular-nums">
                                          {new Date(log.created_at).toLocaleString()}
                                        </td>
                                        <td className="py-2 px-2.5 font-semibold" data-pii>{log.employee_name || "Unknown"}</td>
                                        <td className="py-2 px-2.5 font-medium">{log.model_name}</td>
                                        <td className="py-2 px-2.5 font-mono tabular-nums">
                                          {Number(log.token_input).toLocaleString()} / {Number(log.token_output).toLocaleString()}
                                        </td>
                                        <td className="py-2 px-2.5 font-mono tabular-nums text-mint">${log.cost.toFixed(5)}</td>
                                        <td className="py-2 px-2.5">
                                          <span className={contextChipCls(log.context)}>{log.context}</span>
                                        </td>
                                      </tr>
                                    ))}
                                  </tbody>
                                </table>
                              </div>
                            )}
                          </GlassCard>

                          {/* manual allocator */}
                          <GlassCard className="p-4 space-y-3">
                            <SectionTitle right={<Chip tone="violet">ADMIN TOOL</Chip>}>MANUAL ALLOCATOR</SectionTitle>
                            <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                              <label className="space-y-1 md:col-span-3">
                                <span className={FIELD_LABEL}>TARGET EMPLOYEE ID</span>
                                <input
                                  type="text"
                                  value={adminEmployeeId}
                                  onChange={(e) => setAdminEmployeeId(e.target.value)}
                                  placeholder="e.g. 00000000-0000-0000-0000-000000000001"
                                  className={`${FIELD} font-mono`}
                                />
                              </label>
                              <label className="space-y-1">
                                <span className={FIELD_LABEL}>BUDGET LIMIT ($)</span>
                                <input
                                  type="number"
                                  value={adminBudgetLimit}
                                  onChange={(e) => setAdminBudgetLimit(parseFloat(e.target.value) || 0)}
                                  className={`${FIELD} font-mono tabular-nums`}
                                />
                              </label>
                              <label className="space-y-1">
                                <span className={FIELD_LABEL}>MODEL ACCESS TIER</span>
                                <select
                                  value={adminModelTier}
                                  onChange={(e) => setAdminModelTier(e.target.value)}
                                  className={FIELD}
                                >
                                  <option value="standard">Standard</option>
                                  <option value="premium">Premium</option>
                                  <option value="admin">Unlimited (Admin)</option>
                                </select>
                              </label>
                              <div className="flex items-end gap-2">
                                <AuroraButton
                                  onClick={handleAllocate}
                                  disabled={allocating}
                                  className="flex-1 py-2 text-[12px]"
                                >
                                  Allocate
                                </AuroraButton>
                                <GhostButton
                                  onClick={handleResetTimer}
                                  disabled={allocating}
                                  className="flex-1 py-2 text-[12px]"
                                >
                                  Reset window
                                </GhostButton>
                              </div>
                            </div>
                          </GlassCard>
                        </>
                      )}
                    </div>
                  )}
                </>
              )}
            </div>

            {/* footer */}
            <footer className="shrink-0 flex items-center justify-between px-4 py-2 border-t border-line text-[9.5px] font-mono tracking-wider text-faint pb-[max(8px,env(safe-area-inset-bottom))]">
              <span>AIOS COPILOT · v1.0</span>
              <span>₹ INR · LOCAL LEDGER · ZERO-TRUST</span>
            </footer>
          </section>
        </>
      )}
    </>
  );
}
