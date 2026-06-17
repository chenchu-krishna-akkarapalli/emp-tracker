/**
 * Module Registry — the component integration of `.source_playbook/core_modules`.
 * Every playbook module (Knowledge/MASTER_INDEX.md) is registered here and the
 * shell renders nav, breadcrumbs, and canvases FROM this registry — adding a
 * module to the app means adding an entry + a View, nothing else.
 *
 * status: live = working view · wip = partially implemented · spec = playbook
 * only (renders its Routing Card as a SpecView until built).
 */
import type { ComponentType } from "react";
import { Chip, GlassCard } from "../components/ui";
import { ProfileView } from "./core-hr/ProfileView";
import { TimeView } from "./attendance/TimeView";
import { HRLiveMonitor } from "./attendance/HRLiveMonitor";
import { LeaveView } from "./leave/LeaveView";
import { HRLeaveApprovals } from "./leave/HRLeaveApprovals";
import { PayrollView } from "./payroll/PayrollView";
import { RosterView } from "./shifts/RosterView";
import { RbacView } from "./rbac/RbacView";
import { TimesheetsView } from "./timesheets/TimesheetsView";
import { AutomationView } from "./automation/AutomationView";
import { OnlineSyncView } from "./online-sync/OnlineSyncView";
import { AiMonitoringView } from "./ai-monitoring/AiMonitoringView";
import { RecruitmentView } from "./recruitment/RecruitmentView";
import { OnboardingView } from "./onboarding/OnboardingView";
import { ExitOffboardingView } from "./exit-offboarding/ExitOffboardingView";
import { DocumentsView } from "./documents/DocumentsView";
import { InternsView } from "./interns/InternsView";
import { SalaryRevisionPlanner } from "./compensation/SalaryRevisionPlanner";
import { TravelTripConsole } from "./expense/TravelTripConsole";
import { NineBoxMatrixPlot } from "./performance/NineBoxMatrixPlot";
import { OKRTreeExplorer } from "./okr/OKRTreeExplorer";
import { CurriculumMatrix } from "./lms/CurriculumMatrix";
import { PulseSurveyConsole } from "./engagement/PulseSurveyConsole";
import { ConfidentialGrievanceTerminal } from "./helpdesk/ConfidentialGrievanceTerminal";
import { SanitizedMessagingMatrix } from "./collaboration/SanitizedMessagingMatrix";
import { HikeSanctionGate } from "./compensation/HikeSanctionGate";
import { ReceiptVerificationVault } from "./expense/ReceiptVerificationVault";
import { Anonymous360Feedback } from "./performance/Anonymous360Feedback";
import { KRCheckinCascade } from "./okr/KRCheckinCascade";
import { AssessmentTicker } from "./lms/AssessmentTicker";
import { PeerRecognitionFeed } from "./engagement/PeerRecognitionFeed";
import { IncidentSlaDashboard } from "./helpdesk/IncidentSlaDashboard";
import { BroadcastReadMonitor } from "./collaboration/BroadcastReadMonitor";
import { MetricVarianceRadar } from "./analytics/MetricVarianceRadar";
import { DepartmentsView } from "./core-hr/DepartmentsView";
import { ProjectAdminView } from "./timesheets/ProjectAdminView";

export type ModuleStatus = "live" | "wip" | "spec";
export type GroupId =
  | "home"
  | "people"
  | "time"
  | "money"
  | "growth"
  | "pulse"
  | "intel"
  | "control";

export const COMPONENT_MAP: Record<string, ComponentType> = {
  "core-hr/ProfileView": ProfileView,
  "attendance/TimeView": TimeView,
  "attendance/HRLiveMonitor": HRLiveMonitor,
  "leave/LeaveView": LeaveView,
  "leave/HRLeaveApprovals": HRLeaveApprovals,
  "payroll/PayrollView": PayrollView,
  "shifts/RosterView": RosterView,
  "rbac/RbacView": RbacView,
  "timesheets/TimesheetsView": TimesheetsView,
  "automation/AutomationView": AutomationView,
  "online-sync/OnlineSyncView": OnlineSyncView,
  "ai-monitoring/AiMonitoringView": AiMonitoringView,
  "recruitment/RecruitmentView": RecruitmentView,
  "onboarding/OnboardingView": OnboardingView,
  "exit-offboarding/ExitOffboardingView": ExitOffboardingView,
  "documents/DocumentsView": DocumentsView,
  "interns/InternsView": InternsView,
  "compensation/SalaryRevisionPlanner": SalaryRevisionPlanner,
  "expense/TravelTripConsole": TravelTripConsole,
  "performance/NineBoxMatrixPlot": NineBoxMatrixPlot,
  "okr/OKRTreeExplorer": OKRTreeExplorer,
  "lms/CurriculumMatrix": CurriculumMatrix,
  "engagement/PulseSurveyConsole": PulseSurveyConsole,
  "helpdesk/ConfidentialGrievanceTerminal": ConfidentialGrievanceTerminal,
  "collaboration/SanitizedMessagingMatrix": SanitizedMessagingMatrix,
  "compensation/HikeSanctionGate": HikeSanctionGate,
  "expense/ReceiptVerificationVault": ReceiptVerificationVault,
  "performance/Anonymous360Feedback": Anonymous360Feedback,
  "okr/KRCheckinCascade": KRCheckinCascade,
  "lms/AssessmentTicker": AssessmentTicker,
  "engagement/PeerRecognitionFeed": PeerRecognitionFeed,
  "helpdesk/IncidentSlaDashboard": IncidentSlaDashboard,
  "collaboration/BroadcastReadMonitor": BroadcastReadMonitor,
  "analytics/MetricVarianceRadar": MetricVarianceRadar,
  "core-hr/DepartmentsView": DepartmentsView,
  "timesheets/ProjectAdminView": ProjectAdminView,
};

export type ModuleDef = {
  id: string;
  name: string;
  group: GroupId;
  status: ModuleStatus;
  purpose: string;
  clearance: string;
  playbook: string;
  planned: string[];
  View?: ComponentType;
};

export type GroupDef = { id: GroupId; label: string; glyph: string; sub: string };

export const GROUPS: GroupDef[] = [
  { id: "home", label: "Home", glyph: "◆", sub: "zero-click dashboard" },
  { id: "people", label: "People", glyph: "✦", sub: "core-hr · recruitment · onboarding · exits · documents" },
  { id: "time", label: "Time", glyph: "◔", sub: "attendance · leave · shifts · timesheets" },
  { id: "money", label: "Money", glyph: "▣", sub: "payroll · compensation · expense" },
  { id: "growth", label: "Growth", glyph: "↗", sub: "performance · okr · learning" },
  { id: "pulse", label: "Pulse", glyph: "∿", sub: "engagement · helpdesk · collaboration" },
  { id: "intel", label: "Intelligence", glyph: "✧", sub: "ai-monitoring" },
  { id: "control", label: "Control", glyph: "⛨", sub: "rbac · automation · online-sync" },
];

const pb = (f: string) => `.source_playbook/core_modules/${f}`;

export const MODULES: ModuleDef[] = [
  // ── people ──────────────────────────────────────────────────────────────
  {
    id: "core-hr", name: "People Hub", group: "people", status: "live",
    purpose: "Master employee record store and self-service portal with strict PII isolation.",
    clearance: "ESSAccessControl::*", playbook: pb("PLAYBOOK_CORE_HR.md"),
    planned: [], View: ProfileView,
  },
  {
    id: "departments", name: "Departments", group: "people", status: "live",
    purpose: "Create and manage the org→branch→department tree — heads, budgets, and sub-departments.",
    clearance: "EssAccess::MANAGER_REVIEW", playbook: pb("PLAYBOOK_CORE_HR.md"),
    planned: [], View: DepartmentsView,
  },
  {
    id: "recruitment", name: "Recruitment", group: "people", status: "live",
    purpose: "Sandboxed candidate pipeline and the untrusted→trusted conversion into Core HR.",
    clearance: "OnboardingPermissions::*", playbook: pb("PLAYBOOK_RECRUITMENT_ATS.md"),
    planned: [], View: RecruitmentView,
  },
  {
    id: "onboarding", name: "Onboarding", group: "people", status: "live",
    purpose: "Cross-department onboarding checklists with bitwise ownership and dependency cascades.",
    clearance: "DepartmentOwner::*", playbook: pb("PLAYBOOK_ONBOARDING_ENGINE.md"),
    planned: [], View: OnboardingView,
  },
  {
    id: "interns", name: "Interns", group: "people", status: "live",
    purpose: "ACID Intern CRUD, time-period duration extensions, and conversion to active employee.",
    clearance: "ESSAccessControl::MANAGER_REVIEW", playbook: pb("PLAYBOOK_RECRUITMENT_ATS.md"),
    planned: [], View: InternsView,
  },
  {
    id: "exit-offboarding", name: "Exits", group: "people", status: "live",
    purpose: "Resignation/termination flows, clearance matrix, handovers, and archival locking.",
    clearance: "ExitClearance::*", playbook: pb("PLAYBOOK_EXIT_OFFBOARDING.md"),
    planned: [], View: ExitOffboardingView,
  },
  {
    id: "documents", name: "Documents", group: "people", status: "live",
    purpose: "Encrypted document vault, policy distribution, versioning, and cryptographic e-signatures.",
    clearance: "DocClearance::*", playbook: pb("PLAYBOOK_HR_DOCUMENT_MANAGEMENT.md"),
    planned: [], View: DocumentsView,
  },
  // ── time ────────────────────────────────────────────────────────────────
  {
    id: "attendance", name: "My Attendance", group: "time", status: "live",
    purpose: "Hardware-anchored clock-in/out with monotonic tamper detection and signed punch queue.",
    clearance: "AttendanceClearance::*", playbook: pb("PLAYBOOK_TIME_ATTENDANCE.md"),
    planned: [], View: TimeView,
  },
  {
    id: "hr-live-monitor", name: "Live Monitor", group: "time", status: "live",
    purpose: "Real-time department attendance board with authoritative shift timers and cross-surface punch sync.",
    clearance: "AttendanceClearance::ADJUST_TIMELOGS", playbook: pb("PLAYBOOK_TIME_ATTENDANCE.md"),
    planned: [], View: HRLiveMonitor,
  },
  {
    id: "leave", name: "Leave", group: "time", status: "live",
    purpose: "Tamper-resistant leave balances, tenure-based accruals, blackout policies, approvals.",
    clearance: "LeaveClearance::*", playbook: pb("PLAYBOOK_LEAVE_MANAGEMENT.md"),
    planned: [], View: LeaveView,
  },
  {
    id: "leave-approvals", name: "Leave Approvals", group: "time", status: "live",
    purpose: "Manager approval console — tabbed Pending/Approved/Rejected ledger with live, signed approve/reject controls.",
    clearance: "LeaveClearance::EXECUTE_APPROVALS", playbook: pb("PLAYBOOK_LEAVE_MANAGEMENT.md"),
    planned: [], View: HRLeaveApprovals,
  },
  {
    id: "shifts", name: "Shifts", group: "time", status: "live",
    purpose: "Bitwise 24-hour slot matrices for rota patterns, conflict detection, labor compliance.",
    clearance: "ShiftClearance::*", playbook: pb("PLAYBOOK_SHIFT_MANAGEMENT.md"),
    planned: [], View: RosterView,
  },
  {
    id: "timesheets", name: "Timesheets", group: "time", status: "live",
    purpose: "Project/task allocations, billable logging, invoice-ready aggregation.",
    clearance: "TimesheetClearance::*", playbook: pb("PLAYBOOK_TIMESHEETS_TRACKING.md"),
    planned: [], View: TimesheetsView,
  },
  {
    id: "project-admin", name: "Project Admin", group: "time", status: "live",
    purpose: "Create/manage projects, tasks (billable rates), employee allocations, and per-task checklists.",
    clearance: "TimesheetClearance::MANAGE_PROJECTS", playbook: pb("PLAYBOOK_TIMESHEETS_TRACKING.md"),
    planned: [], View: ProjectAdminView,
  },
  // ── money ───────────────────────────────────────────────────────────────
  {
    id: "payroll", name: "Payroll", group: "money", status: "live",
    purpose: "Gross-to-net pay runs with statutory deductions (TDS, PF, ESI, PT), smart release, SMTP payslips, and SSE notifications.",
    clearance: "PayrollClearance::*", playbook: pb("PLAYBOOK_PAYROLL_MANAGEMENT.md"),
    planned: [], View: PayrollView,
  },
  {
    id: "compensation", name: "Compensation", group: "money", status: "live",
    purpose: "CTC structures, multi-currency salary math, revision history, hike sanction gates.",
    clearance: "CompClearance::*", playbook: pb("PLAYBOOK_COMPENSATION_MANAGEMENT.md"),
    planned: [], View: SalaryRevisionPlanner,
  },
  {
    id: "expense", name: "Expenses", group: "money", status: "live",
    purpose: "Trip requests, claims, receipt vault, policy-violation interceptor, settlements.",
    clearance: "ExpenseClearance::*", playbook: pb("PLAYBOOK_EXPENSE_MANAGEMENT.md"),
    planned: [], View: TravelTripConsole,
  },
  // ── growth ──────────────────────────────────────────────────────────────
  {
    id: "performance", name: "Performance", group: "growth", status: "live",
    purpose: "KRAs, SMART goals, anonymous 360° feedback, appraisal normalization, 9-box grids.",
    clearance: "PerfClearance::*", playbook: pb("PLAYBOOK_PERFORMANCE_MANAGEMENT.md"),
    planned: [], View: NineBoxMatrixPlot,
  },
  {
    id: "okr", name: "OKRs", group: "growth", status: "live",
    purpose: "Multi-tier objective trees, weighted progress rollups, RAG deviation alerts.",
    clearance: "OkrClearance::*", playbook: pb("PLAYBOOK_OKR_MANAGEMENT.md"),
    planned: [], View: OKRTreeExplorer,
  },
  {
    id: "lms", name: "Learning", group: "growth", status: "live",
    purpose: "Course authoring, locked learning paths, native-timed assessments, skill promotion.",
    clearance: "LmsClearance::*", playbook: pb("PLAYBOOK_LEARNING_MANAGEMENT.md"),
    planned: [], View: CurriculumMatrix,
  },
  // ── pulse ───────────────────────────────────────────────────────────────
  {
    id: "engagement", name: "Engagement", group: "pulse", status: "live",
    purpose: "Anonymous pulse surveys, eNPS math, sentiment tracking, peer recognition feeds.",
    clearance: "EngagementClearance::*", playbook: pb("PLAYBOOK_EMPLOYEE_ENGAGEMENT.md"),
    planned: [], View: PulseSurveyConsole,
  },
  {
    id: "helpdesk", name: "Helpdesk", group: "pulse", status: "live",
    purpose: "Confidential grievance/ticket system with anonymous submissions and SLA escalation.",
    clearance: "HelpdeskClearance::*", playbook: pb("PLAYBOOK_HR_HELPDESK.md"),
    planned: [], View: ConfidentialGrievanceTerminal,
  },
  {
    id: "collaboration", name: "Collaboration", group: "pulse", status: "live",
    purpose: "Partitioned channels, sanitized messaging, mandatory-read broadcasts, presence map.",
    clearance: "CollabClearance::*", playbook: pb("PLAYBOOK_TEAM_COLLABORATION.md"),
    planned: [], View: SanitizedMessagingMatrix,
  },
  // ── intelligence ────────────────────────────────────────────────────────

  {
    id: "ai-monitoring", name: "AI Monitoring", group: "intel", status: "live",
    purpose: "Token/cost telemetry across AI providers, session windows, quotas, tray HUD.",
    clearance: "MonitorClearance::*", playbook: pb("PLAYBOOK_SYSTEM_MONITORING.md"),
    planned: [], View: AiMonitoringView,
  },
  {
    id: "analytics", name: "Variance Radar", group: "intel", status: "live",
    purpose: "Enterprise metric snapshots + variance radar for period-over-period deviation alerts.",
    clearance: "MonitorClearance::*", playbook: pb("PLAYBOOK_SYSTEM_MONITORING.md"),
    planned: [], View: MetricVarianceRadar,
  },
  // ── control ─────────────────────────────────────────────────────────────
  {
    id: "rbac", name: "RBAC Security", group: "control", status: "live",
    purpose: "Named roles with 6×4-bit permission matrices, employee assignment with cascading masks, built-in HR role.",
    clearance: "EssAccess::MANAGER_REVIEW", playbook: pb("PLAYBOOK_RBAC_SECURITY.md"),
    planned: [], View: RbacView,
  },
  {
    id: "workflow-automation", name: "Automation", group: "control", status: "live",
    purpose: "Rule engine for triggers, conditions, field mutations, checklists, signed webhooks.",
    clearance: "AutoClearance::*", playbook: pb("HR_Workflow_Automation_Engine.md"),
    planned: [], View: AutomationView,
  },
  {
    id: "online-sync", name: "Online Sync", group: "control", status: "live",
    purpose: "Docker hub backbone — auth, profile, punch sync live across desktop/web/mobile.",
    clearance: "inherits per-module", playbook: pb("PLAYBOOK_ONLINE_SYNC_ECOSYSTEM.md"),
    planned: [], View: OnlineSyncView,
  },
];

export const modulesByGroup = (group: GroupId): ModuleDef[] =>
  MODULES.filter((m) => m.group === group);

export const getModule = (id: string): ModuleDef | undefined =>
  MODULES.find((m) => m.id === id);

export const statusCounts = () => {
  const live = MODULES.filter((m) => m.status === "live").length;
  const wip = MODULES.filter((m) => m.status === "wip").length;
  return { live, wip, spec: MODULES.length - live - wip, total: MODULES.length };
};

const STATUS_TONE = { live: "mint", wip: "amber", spec: "dim" } as const;

export function StatusChip({ status }: { status: ModuleStatus }) {
  return <Chip tone={STATUS_TONE[status]}>{status}</Chip>;
}

/** Routing-card renderer for not-yet-built modules — the playbook IS the UI. */
export function SpecView({ def }: { def: ModuleDef }) {
  return (
    <div className="max-w-[760px] space-y-5">
      <GlassCard className="p-5 space-y-3">
        <div className="flex items-center gap-3">
          <div className="font-display text-[17px] font-semibold">{def.name}</div>
          <StatusChip status={def.status} />
          <Chip tone="violet">{def.clearance}</Chip>
        </div>
        <p className="text-[13.5px] text-dim leading-relaxed">{def.purpose}</p>
        <div className="text-[11px] font-mono text-faint">{def.playbook}</div>
      </GlassCard>

      <GlassCard className="p-5">
        <div className="text-[11px] font-mono tracking-wider text-faint mb-3">
          {def.status === "wip" ? "IMPLEMENTATION STATE" : "PLANNED COMPONENTS (ROUTING CARD)"}
        </div>
        <ul className="space-y-2">
          {def.planned.map((p) => (
            <li key={p} className="flex gap-2.5 text-[13px] text-dim">
              <span className="text-cyan mt-px">▸</span>
              {p}
            </li>
          ))}
        </ul>
        <div className="mt-4 text-[11.5px] text-faint border-t border-line pt-3">
          {def.status === "spec"
            ? "Implementation pending — the routing card above is the build contract. Every mutation will cross the AEGIS gates into the Rust core."
            : "Partially live — remaining items follow the firewall rollout phases."}
        </div>
      </GlassCard>
    </div>
  );
}
