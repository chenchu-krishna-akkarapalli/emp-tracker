/**
 * Surface-aware transport — one React codebase, three surfaces:
 *   desktop  → Tauri IPC into the native Rust core (canonical zero-trust path)
 *   web      → hub REST API (bearer session; AEGIS gates re-hosted server-side)
 *   mobile   → same as web (hybrid), thumb shell handled by the UI layer
 *
 * Contract sources: src-tauri/src/modules/*.rs (desktop) and
 * .source_playbook/Agents/hub-api-engineer.md (web endpoints).
 */
import { invoke } from "@tauri-apps/api/core";
import type {
  AttendanceStateDto,
  PeopleOverviewDto,
  ProfileDto,
  PunchResultDto,
  SessionDto,
  SyncReportDto,
  LeaveBalanceDto,
  LeaveRequestDto,
  SubmitLeaveRequest,
  TeamAbsenceDto,
  ShiftTemplateDto,
  RotaAssignmentDto,
  DefineShiftTemplate,
  CommitRotaAssignment,
  ProjectDto,
  TimesheetEntryDto,
  SubmitTimesheetEntry,
  ProjectAggregateDto,
  PayslipDto,
  PayrollPeriodDto,
  PayrollReadinessItemDto,
  SalaryStructureDto,
  EmployeeSalaryDto,
  TaxDeclarationDto,
  AdjustmentDto,
  PayslipReleaseStatusDto,
  NotificationDto,
  CreatePayrollPeriod,
  SubmitTaxDeclaration,
  UpsertSalaryStructure,
  ApplyManualAdjustment,
  SchedulePayslipRelease,
  RoleDto,
  EmployeeRoleDto,
  CreateRoleReq,
  UpdateRoleReq,
  AssignRoleReq,
  TelemetryReq,
  SettingsReq,
  QuotaDto,
  AllocateCreditsReq,
  ResetTimerReq,
  TelemetryLogDto,
  EnterpriseSummaryDto,
  CandidateDto,
  OnboardingTaskDto,
  SecureDocumentDto,
  ExitRequestDto,
  ExitClearanceDto,
  InternDto,
  ConversionResultDto,
  MonitorMemberDto,
  SalaryRevisionDto,
  HikeGateDto,
  TravelTripDto,
  ExpenseClaimDto,
  PerformanceCycleDto,
  KraRecordDto,
  PeerFeedbackDto,
  OkrObjectiveDto,
  OkrKeyResultDto,
  OkrCheckinDto,
  CourseDto,
  CourseEnrollmentDto,
  SurveyDto,
  PeerRecognitionDto,
  HelpdeskTicketDto,
  HelpdeskThreadDto,
  ChannelDto,
  ChannelMessageDto,
  BroadcastDto,
  ManagedProjectDto,
  AllocationMemberDto,
  ChecklistItemDto,
  BranchDto,
  DepartmentDto,
} from "../types";

const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const API_BASE = (import.meta.env.VITE_API_BASE_URL as string | undefined) ?? "/api";

// ── online-first routing (desktop/mobile) ─────────────────────────────────────
// The hub re-hosts the AEGIS gates server-side, so when the desktop/mobile webview
// can reach the hub we route reads/writes through it (same as web) — that's what
// keeps content in sync across desktop/web/android. The native `invoke` path stays
// the offline fallback. `hubApiBase` is the per-platform hub REST base resolved
// from the native core at login (desktop → localhost, android → 10.0.2.2).
let hubApiBase: string | null = null;
/** True only on desktop/mobile once a hub bearer token is held AND the per-platform
 *  hub base is resolved (online). When false, dual-path methods fall back to the
 *  native `invoke` path (offline). Requires BOTH so we never POST to a bad base. */
function preferHub(): boolean {
  return isTauri && bearerToken() !== null && hubApiBase !== null;
}
function apiBase(): string {
  return hubApiBase ?? API_BASE;
}

// ── web session cache (browser only; desktop session lives in the Rust core) ──
const TOKEN_KEY = "et.token";
// Desktop/mobile hub bearer — persisted in localStorage so online-first survives an
// app restart (sessionStorage is cleared on relaunch). Expires server-side (8h); a
// 401 clears it (see clearWebSession) → native fallback until next login.
const HUB_TOKEN_KEY = "et.hubToken";
const SESSION_KEY = "et.session";
const LAST_PUNCH_KEY = "et.lastPunch";
const SYNCED_KEY = "et.syncedCount";
const DEVICE_KEY = "et.device";

type WebDevice = {
  device_fp: string;
  device_os: string;
  device_specs: string;
  ip_address: string;
  latitude: number | null;
  longitude: number | null;
};

function webDevice(): WebDevice | null {
  const raw = sessionStorage.getItem(DEVICE_KEY);
  return raw ? (JSON.parse(raw) as WebDevice) : null;
}

/** The bearer for hub REST calls: web uses the per-tab sessionStorage token;
 *  desktop/mobile use the durable localStorage hub token (online-first). */
function bearerToken(): string | null {
  return isTauri ? localStorage.getItem(HUB_TOKEN_KEY) : sessionStorage.getItem(TOKEN_KEY);
}
function webSession(): SessionDto | null {
  const raw = sessionStorage.getItem(SESSION_KEY);
  return raw ? (JSON.parse(raw) as SessionDto) : null;
}
function clearWebSession(): void {
  sessionStorage.removeItem(TOKEN_KEY);
  sessionStorage.removeItem(SESSION_KEY);
  localStorage.removeItem(HUB_TOKEN_KEY); // desktop online-first token (401 → native fallback)
  hubApiBase = null;
}

function getWorkstationId(): string {
  if (typeof window === "undefined") return "web";
  let id = localStorage.getItem("et.workstationId");
  if (!id) {
    id = `WEB-${Math.random().toString(36).substring(2, 10).toUpperCase()}`;
    localStorage.setItem("et.workstationId", id);
  }
  return id;
}

/**
 * JSON replacer that makes `JSON.stringify` BigInt-safe. Native `JSON.stringify`
 * throws "Do not know how to serialize a BigInt" on any bigint field (ts-rs DTOs
 * type i64 ids as bigint). i64 fits a JS number for this domain (ids in the
 * thousands), so emit a number when within Number.MAX_SAFE_INTEGER, else a string
 * the hub can still parse. Keeps payloads valid across web/mobile.
 */
function bigintReplacer(_key: string, value: unknown): unknown {
  if (typeof value === "bigint") {
    return value <= BigInt(Number.MAX_SAFE_INTEGER) && value >= BigInt(Number.MIN_SAFE_INTEGER)
      ? Number(value)
      : value.toString();
  }
  return value;
}

async function http<T>(path: string, method: string, body?: unknown): Promise<T> {
  const headers: Record<string, string> = { "content-type": "application/json" };
  const token = bearerToken();
  if (token) headers.authorization = `Bearer ${token}`;
  
  // Attach workstation fingerprint for G1 zero-trust binding
  headers["x-workstation-id"] = getWorkstationId();

  const res = await fetch(`${apiBase()}${path}`, {
    method,
    headers,
    body: body === undefined ? undefined : JSON.stringify(body, bigintReplacer),
  });
  if (!res.ok) {
    if (res.status === 401) clearWebSession(); // expired hub session → honest logout
    throw new Error((await res.text()) || `Request failed (${res.status})`);
  }
  return (await res.json()) as T;
}

function toNum(val: string | bigint | number): number {
  if (typeof val === "bigint") return Number(val);
  if (typeof val === "number") return val;
  const parsed = parseInt(val, 10);
  return isNaN(parsed) ? 0 : parsed;
}
function toNumOrNull(val: string | bigint | number | null | undefined): number | null {
  if (val === null || val === undefined || val === "") return null;
  return toNum(val);
}

export type Surface = "desktop" | "web";

export const transport = {
  surface: (isTauri ? "desktop" : "web") as Surface,

  /** The web workstation fingerprint (G1) — needed to authenticate the SSE stream,
   *  which can't send the `x-workstation-id` header. Matches the session binding. */
  workstationId(): string {
    return getWorkstationId();
  },

  /** This device's verified telemetry (os/specs/ip/coords) captured at login, for
   *  the My Attendance device signature. Null on desktop (collected in the core). */
  deviceInfo(): WebDevice | null {
    return webDevice();
  },

  async currentSession(): Promise<SessionDto | null> {
    if (isTauri) {
      const s = await invoke<SessionDto | null>("current_session");
      // Online-first survives app restart: AuthProvider restores via currentSession
      // (no password), so re-arm the hub base from the durable token here. Without
      // this, preferHub() stays false on every relaunch and the desktop silently
      // reads stale local SQLite instead of the hub (the "data not in sync" bug).
      if (s && hubApiBase === null && localStorage.getItem(HUB_TOKEN_KEY)) {
        try { hubApiBase = await invoke<string>("get_hub_base_url"); } catch { hubApiBase = null; }
      }
      return s;
    }
    return webSession();
  },

  async login(
    code: string,
    password: string,
    os: string = "Unknown OS",
    cpu: string = "Unknown CPU",
    ram: string = "Unknown RAM",
    ipAddress: string = "127.0.0.1",
    latitude: number | null = null,
    longitude: number | null = null
  ): Promise<SessionDto> {
    if (isTauri) {
      const session = await invoke<SessionDto>("login_local", {
        code,
        password,
        os,
        cpu,
        ram,
        ipAddress,
        latitude,
        longitude,
      });
      // Online-first bootstrap: resolve the per-platform hub base and obtain a hub
      // bearer token so dual-path methods route through the hub (content stays in
      // sync with web/android). Best-effort — if the hub is unreachable we stay on
      // the native path (preferHub() → false), i.e. the app still works offline.
      try {
        hubApiBase = await invoke<string>("get_hub_base_url");
        const hub = await http<{ token: string; session: SessionDto }>("/v1/auth/login_local", "POST", {
          employee_code: code,
          password,
          os,
          cpu,
          ram,
          ip_address: ipAddress,
          latitude,
          longitude,
        });
        localStorage.setItem(HUB_TOKEN_KEY, hub.token); // durable → survives relaunch
      } catch {
        hubApiBase = null; // offline → native fallback
        localStorage.removeItem(HUB_TOKEN_KEY);
      }
      return session;
    }
    const out = await http<{ token: string; session: SessionDto }>("/v1/auth/login_local", "POST", {
      employee_code: code,
      password,
      os,
      cpu,
      ram,
      ip_address: ipAddress,
      latitude,
      longitude,
    });
    sessionStorage.setItem(TOKEN_KEY, out.token);
    sessionStorage.setItem(SESSION_KEY, JSON.stringify(out.session));
    // Cache this device's telemetry so punches can carry it (device binding +
    // monitor transparency). On the browser the fingerprint anchors to the
    // workstation id; native specs collection is the desktop/mobile core's job.
    const cores = (cpu.match(/\d+/)?.[0]) ?? "?";
    const ramGb = (ram.match(/\d+/)?.[0]) ?? "?";
    const device: WebDevice = {
      device_fp: getWorkstationId(),
      device_os: os,
      device_specs: `${cores}-Core · ${ramGb}GB RAM`,
      ip_address: ipAddress,
      latitude,
      longitude,
    };
    sessionStorage.setItem(DEVICE_KEY, JSON.stringify(device));
    return out.session;
  },

  async logout(): Promise<void> {
    if (isTauri) {
      clearWebSession(); // drop the hub bearer so preferHub() → false
      hubApiBase = null;
      return invoke<void>("logout");
    }
    clearWebSession();
  },

  async getProfile(): Promise<ProfileDto> {
    if (isTauri && !preferHub()) return invoke<ProfileDto>("get_my_profile");
    return http<ProfileDto>("/v1/profile", "GET");
  },

  async getPeopleOverview(): Promise<PeopleOverviewDto> {
    if (isTauri && !preferHub()) return invoke<PeopleOverviewDto>("get_people_overview");
    return http<PeopleOverviewDto>("/v1/people/overview", "GET");
  },

  async updateProfile(update: Record<string, string>): Promise<ProfileDto> {
    if (isTauri && !preferHub()) return invoke<ProfileDto>("apply_profile_self_service_update", { update });
    return http<ProfileDto>("/v1/profile", "PUT", update);
  },

  async punch(eventType: "in" | "out"): Promise<PunchResultDto> {
    if (isTauri) return invoke<PunchResultDto>("punch", { eventType });
    // Web surface has no offline queue — punches post straight to the hub ledger.
    const session = webSession();
    if (!session) throw new Error("Access denied: no active session");
    const occurredAt = new Date().toISOString();
    const dev = webDevice();
    await fetch(`${API_BASE}/v1/sync/punch`, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        "x-workstation-id": getWorkstationId(),
      },
      body: JSON.stringify({
        events: [
          {
            employee_id: session.employee_id,
            event_type: eventType,
            occurred_at: occurredAt,
            verified_offline: false,
            device_sig: "web-client",
            device_fp: dev?.device_fp ?? getWorkstationId(),
            device_os: dev?.device_os ?? null,
            device_specs: dev?.device_specs ?? null,
            ip_address: dev?.ip_address ?? null,
            latitude: dev?.latitude ?? null,
            longitude: dev?.longitude ?? null,
            device_type: "Web",
          },
        ],
      }),
    }).then(async (res) => {
      if (!res.ok) throw new Error((await res.text()) || `Punch rejected (${res.status})`);
    });
    sessionStorage.setItem(LAST_PUNCH_KEY, JSON.stringify({ event_type: eventType, occurred_at: occurredAt }));
    sessionStorage.setItem(SYNCED_KEY, String(Number(sessionStorage.getItem(SYNCED_KEY) ?? "0") + 1));
    return {
      accepted: true,
      event_type: eventType,
      occurred_at: occurredAt,
      verified_offline: false,
      queued: 0,
    };
  },

  async attendanceState(): Promise<AttendanceStateDto> {
    if (isTauri) return invoke<AttendanceStateDto>("get_attendance_state");
    // Authoritative state from the hub (source of record) — no local presumption.
    // Falls back to the cached last punch only if the hub is unreachable.
    try {
      const s = await http<{
        status: string;
        occurred_at: string | null;
        device_type: string | null;
        device_os: string | null;
        device_specs: string | null;
        ip_address: string | null;
        latitude: number | null;
        longitude: number | null;
        chain_verified: boolean;
      }>("/v1/attendance/state", "GET");
      return {
        last_event_type: s.status === "never" ? null : s.status,
        last_occurred_at: s.occurred_at,
        queued: 0,
        synced_total: Number(sessionStorage.getItem(SYNCED_KEY) ?? "0"),
        device_type: s.device_type,
        device_os: s.device_os,
        device_specs: s.device_specs,
        ip_address: s.ip_address,
        latitude: s.latitude,
        longitude: s.longitude,
        chain_verified: s.chain_verified,
      };
    } catch {
      const last = sessionStorage.getItem(LAST_PUNCH_KEY);
      const parsed = last ? (JSON.parse(last) as { event_type: string; occurred_at: string }) : null;
      return {
        last_event_type: parsed?.event_type ?? null,
        last_occurred_at: parsed?.occurred_at ?? null,
        queued: 0,
        synced_total: Number(sessionStorage.getItem(SYNCED_KEY) ?? "0"),
        device_type: null,
        device_os: null,
        device_specs: null,
        ip_address: null,
        latitude: null,
        longitude: null,
        chain_verified: false,
      };
    }
  },

  async syncQueue(): Promise<SyncReportDto> {
    if (isTauri) return invoke<SyncReportDto>("sync_punch_queue");
    return { uploaded: 0, remaining: 0, hub: "direct (web posts straight to the hub)" };
  },

  // HR Live Monitor — department roster from the hub (source of record). Desktop
  // proxies through the Rust core (CSP blocks a direct webview fetch to the hub).
  async getAttendanceMonitor(): Promise<MonitorMemberDto[]> {
    if (isTauri && !preferHub()) return invoke<MonitorMemberDto[]>("get_attendance_monitor");
    return http<MonitorMemberDto[]>("/v1/attendance/monitor", "GET");
  },

  async getLeaveBalances(): Promise<LeaveBalanceDto[]> {
    if (isTauri && !preferHub()) return invoke<LeaveBalanceDto[]>("get_leave_balances");
    return http<LeaveBalanceDto[]>("/v1/leave/balances", "GET");
  },

  async submitLeaveRequest(req: SubmitLeaveRequest): Promise<string> {
    if (isTauri && !preferHub()) return invoke<string>("submit_leave_request", { req });
    return http<string>("/v1/leave/request", "POST", req);
  },

  async getLeaveRequests(): Promise<LeaveRequestDto[]> {
    if (isTauri && !preferHub()) return invoke<LeaveRequestDto[]>("get_leave_requests");
    return http<LeaveRequestDto[]>("/v1/leave/requests", "GET");
  },

  async approveLeaveRequest(requestId: string): Promise<void> {
    // Tauri v2 auto-converts the Rust `request_id` param to the camelCase invoke key
    // `requestId`, so the KEY must stay camelCase (Bug bug-3 §2). The real fix is the
    // TYPE: `request_id` is an i64, so the stringified id is sent as a number via
    // `toNum` — serde rejects a JSON string for an i64.
    if (isTauri && !preferHub()) return invoke<void>("approve_leave_request", { requestId: toNum(requestId) });
    return http<void>(`/v1/leave/request/${requestId}/approve`, "POST");
  },

  async rejectLeaveRequest(requestId: string): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("reject_leave_request", { requestId: toNum(requestId) });
    return http<void>(`/v1/leave/request/${requestId}/reject`, "POST");
  },

  async getTeamAbsences(startDate: string, endDate: string): Promise<TeamAbsenceDto[]> {
    if (isTauri && !preferHub()) return invoke<TeamAbsenceDto[]>("get_team_absences", { startDate, endDate });
    return http<TeamAbsenceDto[]>(`/v1/leave/team-absences?start_date=${startDate}&end_date=${endDate}`, "GET");
  },

  async getShiftTemplates(): Promise<ShiftTemplateDto[]> {
    if (isTauri && !preferHub()) return invoke<ShiftTemplateDto[]>("get_shift_templates");
    return http<ShiftTemplateDto[]>("/v1/shifts/templates", "GET");
  },

  async defineShiftTemplate(req: DefineShiftTemplate): Promise<string> {
    if (isTauri && !preferHub()) return invoke<string>("define_shift_template", { req });
    return http<string>("/v1/shifts/templates", "POST", req);
  },

  async getRotaAssignments(startDate: string, endDate: string): Promise<RotaAssignmentDto[]> {
    if (isTauri && !preferHub()) return invoke<RotaAssignmentDto[]>("get_rota_assignments", { startDate, endDate });
    return http<RotaAssignmentDto[]>(`/v1/shifts/assignments?start_date=${startDate}&end_date=${endDate}`, "GET");
  },

  async commitRotaAssignment(req: CommitRotaAssignment): Promise<string> {
    if (isTauri && !preferHub()) return invoke<string>("commit_rota_assignment", { req });
    return http<string>("/v1/shifts/assignments", "POST", req);
  },

  // ── Timesheets ──────────────────────────────────────────────────────────────

  async getMyProjects(): Promise<ProjectDto[]> {
    if (isTauri && !preferHub()) return invoke<ProjectDto[]>("get_projects");
    return http<ProjectDto[]>("/v1/timesheets/projects", "GET");
  },

  async getMyTimesheetEntries(startDate: string, endDate: string): Promise<TimesheetEntryDto[]> {
    if (isTauri && !preferHub()) return invoke<TimesheetEntryDto[]>("get_timesheet_entries", { startDate, endDate });
    return http<TimesheetEntryDto[]>(`/v1/timesheets/entries?start_date=${startDate}&end_date=${endDate}`, "GET");
  },

  async submitTimesheetEntry(req: SubmitTimesheetEntry): Promise<string> {
    if (isTauri && !preferHub()) return invoke<string>("submit_timesheet_entry", { req });
    return http<string>("/v1/timesheets/entries", "POST", req);
  },

  async getBillableReport(startDate: string, endDate: string): Promise<ProjectAggregateDto[]> {
    if (isTauri && !preferHub()) return invoke<ProjectAggregateDto[]>("get_billing_report", { startDate, endDate });
    return http<ProjectAggregateDto[]>(`/v1/timesheets/billing-report?start_date=${startDate}&end_date=${endDate}`, "GET");
  },

  // ── Project / Task / Checklist administration (MANAGE_PROJECTS) ──────────────

  async getManagedProjects(): Promise<ManagedProjectDto[]> {
    if (isTauri && !preferHub()) return invoke<ManagedProjectDto[]>("get_managed_projects");
    return http<ManagedProjectDto[]>("/v1/timesheets/admin/projects", "GET");
  },

  async createProject(name: string, customerName: string): Promise<bigint> {
    if (isTauri && !preferHub()) return invoke<bigint>("create_project", { name, customerName });
    return http<bigint>("/v1/timesheets/admin/projects", "POST", { name, customer_name: customerName });
  },

  async updateProject(id: string | bigint | number, name: string, customerName: string): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("update_project", { id: toNum(id), name, customerName });
    return http<void>(`/v1/timesheets/admin/projects/${id}`, "PUT", { name, customer_name: customerName });
  },

  async deleteProject(id: string | bigint | number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("delete_project", { id: toNum(id) });
    return http<void>(`/v1/timesheets/admin/projects/${id}`, "DELETE");
  },

  async getProjectRoster(projectId: string | bigint | number): Promise<AllocationMemberDto[]> {
    if (isTauri && !preferHub()) return invoke<AllocationMemberDto[]>("get_project_roster", { projectId: toNum(projectId) });
    return http<AllocationMemberDto[]>(`/v1/timesheets/admin/projects/${projectId}/roster`, "GET");
  },

  async setProjectAllocation(projectId: string | bigint | number, employeeId: string | bigint | number, allocate: boolean): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("set_project_allocation", { projectId: toNum(projectId), employeeId: toNum(employeeId), allocate });
    return http<void>(`/v1/timesheets/admin/projects/${projectId}/allocations`, "POST", { employee_id: toNum(employeeId), allocate });
  },

  async createTask(projectId: string | bigint | number, name: string, isBillable: boolean, billingRate: number): Promise<bigint> {
    if (isTauri && !preferHub()) return invoke<bigint>("create_task", { projectId: toNum(projectId), name, isBillable, billingRate });
    return http<bigint>(`/v1/timesheets/admin/projects/${projectId}/tasks`, "POST", { name, is_billable: isBillable, billing_rate: billingRate });
  },

  async updateTask(id: string | bigint | number, name: string, isBillable: boolean, billingRate: number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("update_task", { id: toNum(id), name, isBillable, billingRate });
    return http<void>(`/v1/timesheets/admin/tasks/${id}`, "PUT", { name, is_billable: isBillable, billing_rate: billingRate });
  },

  async deleteTask(id: string | bigint | number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("delete_task", { id: toNum(id) });
    return http<void>(`/v1/timesheets/admin/tasks/${id}`, "DELETE");
  },

  async getTaskChecklist(taskId: string | bigint | number): Promise<ChecklistItemDto[]> {
    if (isTauri && !preferHub()) return invoke<ChecklistItemDto[]>("get_task_checklist", { taskId: toNum(taskId) });
    return http<ChecklistItemDto[]>(`/v1/timesheets/tasks/${taskId}/checklist`, "GET");
  },

  async addChecklistItem(taskId: string | bigint | number, label: string): Promise<bigint> {
    if (isTauri && !preferHub()) return invoke<bigint>("add_checklist_item", { taskId: toNum(taskId), label });
    return http<bigint>(`/v1/timesheets/tasks/${taskId}/checklist`, "POST", { label });
  },

  async toggleChecklistItem(id: string | bigint | number, isDone: boolean): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("toggle_checklist_item", { id: toNum(id), isDone });
    return http<void>(`/v1/timesheets/checklist/${id}`, "PUT", { is_done: isDone });
  },

  async deleteChecklistItem(id: string | bigint | number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("delete_checklist_item", { id: toNum(id) });
    return http<void>(`/v1/timesheets/checklist/${id}`, "DELETE");
  },

  // ── Department management (Core HR · MANAGER_REVIEW) ─────────────────────────

  async getBranches(): Promise<BranchDto[]> {
    if (isTauri && !preferHub()) return invoke<BranchDto[]>("get_branches");
    return http<BranchDto[]>("/v1/core-hr/branches", "GET");
  },

  async getDepartments(): Promise<DepartmentDto[]> {
    if (isTauri && !preferHub()) return invoke<DepartmentDto[]>("get_departments");
    return http<DepartmentDto[]>("/v1/core-hr/departments", "GET");
  },

  async createDepartment(
    name: string,
    branchId: string | bigint | number,
    parentId: string | bigint | number | null,
    departmentHeadId: string | bigint | number | null,
    budgetLimit: number,
  ): Promise<bigint> {
    const input = {
      name,
      branch_id: toNum(branchId),
      parent_id: toNumOrNull(parentId),
      department_head_id: toNumOrNull(departmentHeadId),
      budget_limit: budgetLimit,
    };
    if (isTauri && !preferHub()) return invoke<bigint>("create_department", { input });
    return http<bigint>("/v1/core-hr/departments", "POST", input);
  },

  async updateDepartment(
    id: string | bigint | number,
    name: string,
    branchId: string | bigint | number,
    parentId: string | bigint | number | null,
    departmentHeadId: string | bigint | number | null,
    budgetLimit: number,
  ): Promise<void> {
    const input = {
      name,
      branch_id: toNum(branchId),
      parent_id: toNumOrNull(parentId),
      department_head_id: toNumOrNull(departmentHeadId),
      budget_limit: budgetLimit,
    };
    if (isTauri && !preferHub()) return invoke<void>("update_department", { id: toNum(id), input });
    return http<void>(`/v1/core-hr/departments/${id}`, "PUT", input);
  },

  async deleteDepartment(id: string | bigint | number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("delete_department", { id: toNum(id) });
    return http<void>(`/v1/core-hr/departments/${id}`, "DELETE");
  },

  // ── Payroll ────────────────────────────────────────────────────────────────

  async getPayrollPeriods(status?: string): Promise<PayrollPeriodDto[]> {
    const qs = status ? `?status=${encodeURIComponent(status)}` : "";
    if (isTauri && !preferHub()) return invoke<PayrollPeriodDto[]>("get_payroll_periods", { status });
    return http<PayrollPeriodDto[]>(`/v1/payroll/periods${qs}`, "GET");
  },

  async createPayrollPeriod(req: CreatePayrollPeriod): Promise<{ id: string }> {
    if (isTauri && !preferHub()) return invoke<{ id: string }>("create_payroll_period", { req });
    return http<{ id: string }>("/v1/payroll/periods", "POST", req);
  },

  async computePayrollReadiness(periodId: string): Promise<{ items: PayrollReadinessItemDto[]; total: number }> {
    if (isTauri && !preferHub()) return invoke("compute_payroll_readiness", { periodId });
    return http(`/v1/payroll/periods/${periodId}/readiness`, "POST");
  },

  async processPayrollRun(periodId: string): Promise<{ processed: number; status: string }> {
    if (isTauri && !preferHub()) return invoke("process_payroll_run", { periodId });
    return http(`/v1/payroll/periods/${periodId}/process`, "POST");
  },

  async getPayrollEntries(periodId: string): Promise<PayslipDto[]> {
    if (isTauri && !preferHub()) return invoke<PayslipDto[]>("get_payroll_entries", { periodId });
    return http<PayslipDto[]>(`/v1/payroll/periods/${periodId}/entries`, "GET");
  },

  async applyManualAdjustment(req: ApplyManualAdjustment): Promise<AdjustmentDto> {
    if (isTauri && !preferHub()) return invoke<AdjustmentDto>("apply_manual_adjustment", { req });
    return http<AdjustmentDto>(`/v1/payroll/entries/${req.entry_id}/adjust`, "POST", req);
  },

  async markEntryReviewed(entryId: string): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("mark_entry_reviewed", { entryId });
    return http<void>(`/v1/payroll/entries/${entryId}/review`, "POST");
  },

  async approvePayrollRun(periodId: string): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("approve_payroll_run", { periodId });
    return http<void>(`/v1/payroll/periods/${periodId}/approve`, "POST");
  },

  async schedulePayslipRelease(req: SchedulePayslipRelease): Promise<{ released: number; immediate: boolean }> {
    if (isTauri && !preferHub()) return invoke("schedule_payslip_release", { req });
    return http(`/v1/payroll/periods/${req.period_id}/release`, "POST", req);
  },

  async executePendingReleases(): Promise<number> {
    if (isTauri) return invoke<number>("execute_pending_releases");
    return 0; // Web: hub handles scheduled releases server-side
  },

  async getPayslipReleaseStatus(periodId: string): Promise<PayslipReleaseStatusDto[]> {
    if (isTauri && !preferHub()) return invoke<PayslipReleaseStatusDto[]>("get_payslip_release_status", { periodId });
    return http<PayslipReleaseStatusDto[]>(`/v1/payroll/periods/${periodId}/release-status`, "GET");
  },

  async getMyPayslip(periodId: string): Promise<PayslipDto> {
    if (isTauri && !preferHub()) return invoke<PayslipDto>("get_my_payslip", { periodId });
    return http<PayslipDto>(`/v1/payroll/payslip/${periodId}`, "GET");
  },

  getPayslipDownloadUrl(periodId: string): string {
    return `${apiBase()}/v1/payroll/payslip/${periodId}/download`;
  },

  async getEmailLogs(): Promise<any[]> {
    if (isTauri) return [];
    return http<any[]>("/v1/payroll/email-logs", "GET");
  },

  async getSalaryStructures(): Promise<SalaryStructureDto[]> {
    if (isTauri && !preferHub()) return invoke<SalaryStructureDto[]>("get_salary_structures");
    return http<SalaryStructureDto[]>("/v1/payroll/structures", "GET");
  },

  async upsertSalaryStructure(req: UpsertSalaryStructure): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("upsert_salary_structure", { req });
    return http<void>("/v1/payroll/structures", "POST", req);
  },

  async getEmployeeSalaries(): Promise<EmployeeSalaryDto[]> {
    if (isTauri && !preferHub()) return invoke<EmployeeSalaryDto[]>("get_employee_salaries");
    return http<EmployeeSalaryDto[]>("/v1/payroll/employee-salaries", "GET");
  },

  async getTaxDeclaration(): Promise<TaxDeclarationDto | null> {
    if (isTauri && !preferHub()) return invoke<TaxDeclarationDto | null>("get_tax_declaration");
    return http<TaxDeclarationDto | null>("/v1/payroll/tax-declaration", "GET");
  },

  async submitTaxDeclaration(req: SubmitTaxDeclaration): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("submit_tax_declaration", { req });
    return http<void>("/v1/payroll/tax-declaration", "POST", req);
  },

  // ── RBAC ───────────────────────────────────────────────────────────────────

  async listRoles(): Promise<RoleDto[]> {
    if (isTauri && !preferHub()) return invoke<RoleDto[]>("list_roles");
    return http<RoleDto[]>("/v1/rbac/roles", "GET");
  },

  async createRole(req: CreateRoleReq): Promise<RoleDto> {
    if (isTauri && !preferHub()) return invoke<RoleDto>("create_role", { req });
    return http<RoleDto>("/v1/rbac/roles", "POST", req);
  },

  async updateRole(req: UpdateRoleReq): Promise<RoleDto> {
    if (isTauri && !preferHub()) return invoke<RoleDto>("update_role", { req });
    return http<RoleDto>(`/v1/rbac/roles/${req.role_id}`, "PUT", req);
  },

  async deleteRole(roleId: string): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("delete_role", { roleId });
    return http<void>(`/v1/rbac/roles/${roleId}`, "DELETE");
  },

  async assignRole(req: AssignRoleReq): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("assign_role", { req });
    return http<void>("/v1/rbac/assign", "POST", req);
  },

  async unassignRole(employeeId: string): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("unassign_role", { employeeId });
    return http<void>(`/v1/rbac/unassign/${employeeId}`, "POST");
  },

  async getEmployeesWithRoles(): Promise<EmployeeRoleDto[]> {
    if (isTauri && !preferHub()) return invoke<EmployeeRoleDto[]>("get_employees_with_roles");
    return http<EmployeeRoleDto[]>("/v1/rbac/employees", "GET");
  },

  // ── Notifications ──────────────────────────────────────────────────────────

  async getNotifications(limit = 50): Promise<NotificationDto[]> {
    if (isTauri && !preferHub()) return invoke<NotificationDto[]>("get_notifications", { limit });
    return http<NotificationDto[]>("/v1/notifications", "GET");
  },

  async markNotificationRead(id: string): Promise<number> {
    if (isTauri && !preferHub()) return invoke<number>("mark_notification_read", { notificationId: id });
    const res = await http<{ count: number }>(`/v1/notifications/${id}/read`, "POST");
    return res.count;
  },

  async markAllNotificationsRead(): Promise<void> {
    if (isTauri) {
      await invoke<number>("mark_all_notifications_read");
      return;
    }
    return http<void>("/v1/notifications/read-all", "POST");
  },

  async getUnreadNotificationCount(): Promise<number> {
    if (isTauri && !preferHub()) return invoke<number>("get_unread_notification_count");
    const res = await http<{ count: number }>("/v1/notifications/unread-count", "GET");
    return res.count;
  },



  async logCliInvocation(req: TelemetryReq): Promise<number> {
    if (isTauri && !preferHub()) return invoke<number>("log_cli_invocation_local", { req });
    const res = await http<{ status: string; cost: number }>("/v1/ai-monitoring/telemetry", "POST", req);
    return res.cost;
  },

  async getQuotaState(): Promise<QuotaDto> {
    if (isTauri && !preferHub()) return invoke<QuotaDto>("get_local_quota_state");
    return http<QuotaDto>("/v1/ai-monitoring/quota", "GET");
  },

  async updateHudSettings(req: SettingsReq): Promise<string> {
    if (isTauri && !preferHub()) return invoke<string>("update_local_hud_settings", { req });
    const res = await http<{ status: string }>("/v1/ai-monitoring/settings", "POST", req);
    return res.status;
  },

  async allocateCredits(req: AllocateCreditsReq): Promise<string> {
    if (isTauri && !preferHub()) return invoke<string>("allocate_local_credits", { req });
    const res = await http<{ status: string }>("/v1/ai-monitoring/allocate", "POST", req);
    return res.status;
  },

  async resetTimers(req: ResetTimerReq): Promise<string> {
    if (isTauri && !preferHub()) return invoke<string>("reset_local_timers", { req });
    const res = await http<{ status: string }>("/v1/ai-monitoring/reset", "POST", req);
    return res.status;
  },

  async verifySessionIntegrity(provider: "claude" | "cursor" | "gemini" | "copilot" | "codex" | "openai" | "antigravity"): Promise<boolean> {
    if (isTauri) return invoke<boolean>("verify_session_integrity", { provider });
    return false;
  },

  async getTelemetryHistory(): Promise<TelemetryLogDto[]> {
    if (isTauri && !preferHub()) return invoke<TelemetryLogDto[]>("get_local_telemetry_history");
    return http<TelemetryLogDto[]>("/v1/ai-monitoring/my-history", "GET");
  },

  async getEnterpriseLogs(): Promise<TelemetryLogDto[]> {
    if (isTauri && !preferHub()) return invoke<TelemetryLogDto[]>("get_local_enterprise_logs");
    return http<TelemetryLogDto[]>("/v1/ai-monitoring/enterprise/logs", "GET");
  },

  async getEnterpriseSummary(): Promise<EnterpriseSummaryDto> {
    if (isTauri && !preferHub()) return invoke<EnterpriseSummaryDto>("get_local_enterprise_summary");
    return http<EnterpriseSummaryDto>("/v1/ai-monitoring/enterprise/summary", "GET");
  },

  async getCandidates(): Promise<CandidateDto[]> {
    if (isTauri && !preferHub()) return invoke<CandidateDto[]>("get_candidates");
    return http<CandidateDto[]>("/v1/recruitment/candidates", "GET");
  },

  async convertCandidateToEmployee(candidateId: string | bigint | number): Promise<string> {
    if (isTauri && !preferHub()) return invoke<string>("convert_candidate_to_employee", { candidateId: toNum(candidateId) });
    return http<string>("/v1/recruitment/convert", "POST", { candidate_id: toNum(candidateId) });
  },

  async getOnboardingTasks(employeeId: string | bigint | number): Promise<OnboardingTaskDto[]> {
    if (isTauri && !preferHub()) return invoke<OnboardingTaskDto[]>("get_onboarding_tasks", { employeeId: toNum(employeeId) });
    return http<OnboardingTaskDto[]>(`/v1/onboarding/tasks?employee_id=${employeeId}`, "GET");
  },

  async finalizeOnboardingTask(taskId: string | bigint | number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("finalize_onboarding_task", { taskId: toNum(taskId) });
    return http<void>("/v1/onboarding/finalize", "POST", { task_id: toNum(taskId) });
  },

  async getSecureDocuments(employeeId: string | bigint | number): Promise<SecureDocumentDto[]> {
    if (isTauri && !preferHub()) return invoke<SecureDocumentDto[]>("get_secure_documents", { employeeId: toNum(employeeId) });
    return http<SecureDocumentDto[]>(`/v1/documents/list?employee_id=${employeeId}`, "GET");
  },

  async applyCryptographicSignature(documentId: string | bigint | number, signature: string): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("apply_cryptographic_signature", { documentId: toNum(documentId), signature });
    return http<void>("/v1/documents/sign", "POST", { document_id: toNum(documentId), signature });
  },

  async getExitRequests(): Promise<ExitRequestDto[]> {
    if (isTauri && !preferHub()) return invoke<ExitRequestDto[]>("get_exit_requests");
    return http<ExitRequestDto[]>("/v1/exit/requests", "GET");
  },

  async getExitClearances(exitRequestId: string | bigint | number): Promise<ExitClearanceDto[]> {
    if (isTauri && !preferHub()) return invoke<ExitClearanceDto[]>("get_exit_clearances", { exitRequestId: toNum(exitRequestId) });
    return http<ExitClearanceDto[]>(`/v1/exit/clearances?exit_request_id=${exitRequestId}`, "GET");
  },

  async initiateExit(employeeId: string | bigint | number, category: string, reason: string, lastWorkingDay: string): Promise<string> {
    if (isTauri && !preferHub()) return invoke<string>("initiate_exit", { employeeId: toNum(employeeId), category, reason, lastWorkingDay });
    return http<string>("/v1/exit/initiate", "POST", { employee_id: toNum(employeeId), category, reason, last_working_day: lastWorkingDay });
  },

  async updateClearanceStatus(exitRequestId: string | bigint | number, department: string): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("update_clearance_status", { exitRequestId: toNum(exitRequestId), department });
    return http<void>("/v1/exit/clear", "POST", { exit_request_id: toNum(exitRequestId), department });
  },

  async createCandidate(name: string, email: string, onboardingStage: string, mappedEquipment: string): Promise<string> {
    if (isTauri && !preferHub()) return invoke<string>("create_candidate", { name, email, onboardingStage, mappedEquipment });
    return http<string>("/v1/recruitment/candidates", "POST", { name, email, onboarding_stage: onboardingStage, mapped_equipment: mappedEquipment });
  },

  async updateCandidate(id: string | bigint | number, name: string, email: string, onboardingStage: string, mappedEquipment: string): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("update_candidate", { id: toNum(id), name, email, onboardingStage, mappedEquipment });
    return http<void>(`/v1/recruitment/candidates/${id}`, "PUT", { name, email, onboarding_stage: onboardingStage, mapped_equipment: mappedEquipment });
  },

  async deleteCandidate(id: string | bigint | number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("delete_candidate", { id: toNum(id) });
    return http<void>(`/v1/recruitment/candidates/${id}`, "DELETE");
  },

  async createOnboardingTask(employeeId: string | bigint | number, taskName: string, departmentMask: number, status: string, dependencyId: string | bigint | number | null, documentId: string | bigint | number | null): Promise<string> {
    if (isTauri) {
      return invoke<string>("create_onboarding_task", {
        employeeId: toNum(employeeId),
        taskName,
        departmentMask,
        status,
        dependencyId: toNumOrNull(dependencyId),
        documentId: toNumOrNull(documentId),
      });
    }
    return http<string>("/v1/onboarding/tasks", "POST", {
      employee_id: toNum(employeeId),
      task_name: taskName,
      department_mask: departmentMask,
      status,
      dependency_id: toNumOrNull(dependencyId),
      document_id: toNumOrNull(documentId),
    });
  },

  async updateOnboardingTask(id: string | bigint | number, taskName: string, departmentMask: number, status: string, dependencyId: string | bigint | number | null, documentId: string | bigint | number | null): Promise<void> {
    if (isTauri) {
      return invoke<void>("update_onboarding_task", {
        id: toNum(id),
        taskName,
        departmentMask,
        status,
        dependencyId: toNumOrNull(dependencyId),
        documentId: toNumOrNull(documentId),
      });
    }
    return http<void>(`/v1/onboarding/tasks/${id}`, "PUT", {
      task_name: taskName,
      department_mask: departmentMask,
      status,
      dependency_id: toNumOrNull(dependencyId),
      document_id: toNumOrNull(documentId),
    });
  },

  async deleteOnboardingTask(id: string | bigint | number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("delete_onboarding_task", { id: toNum(id) });
    return http<void>(`/v1/onboarding/tasks/${id}`, "DELETE");
  },

  async createSecureDocument(employeeId: string | bigint | number, title: string, documentType: string, fileHash: string): Promise<string> {
    if (isTauri && !preferHub()) return invoke<string>("create_secure_document", { employeeId: toNum(employeeId), title, documentType, fileHash });
    return http<string>("/v1/documents", "POST", { employee_id: toNum(employeeId), title, document_type: documentType, file_hash: fileHash });
  },

  async updateSecureDocument(id: string | bigint | number, title: string, documentType: string, fileHash: string, signature: string | null, status: string): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("update_secure_document", { id: toNum(id), title, documentType, fileHash, signature, status });
    return http<void>(`/v1/documents/${id}`, "PUT", { title, document_type: documentType, file_hash: fileHash, signature, status });
  },

  async deleteSecureDocument(id: string | bigint | number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("delete_secure_document", { id: toNum(id) });
    return http<void>(`/v1/documents/${id}`, "DELETE");
  },

  async updateExitRequest(id: string | bigint | number, category: string, reason: string, lastWorkingDay: string, status: string): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("update_exit_request", { id: toNum(id), category, reason, lastWorkingDay, status });
    return http<void>(`/v1/exit/requests/${id}`, "PUT", { category, reason, last_working_day: lastWorkingDay, status });
  },

  async deleteExitRequest(id: string | bigint | number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("delete_exit_request", { id: toNum(id) });
    return http<void>(`/v1/exit/requests/${id}`, "DELETE");
  },

  async getInterns(): Promise<InternDto[]> {
    if (isTauri && !preferHub()) return invoke<InternDto[]>("get_interns");
    return http<InternDto[]>("/v1/people/interns", "GET");
  },

  async createIntern(name: string, email: string, startDate: string, endDate: string): Promise<string> {
    if (isTauri && !preferHub()) return invoke<string>("create_intern", { name, email, startDate, endDate });
    return http<string>("/v1/people/interns", "POST", { name, email, start_date: startDate, end_date: endDate });
  },

  async updateIntern(id: string | bigint | number, name: string, email: string, startDate: string, endDate: string, status: string): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("update_intern", { id: toNum(id), name, email, startDate, endDate, status });
    return http<void>(`/v1/people/interns/${id}`, "PUT", { name, email, start_date: startDate, end_date: endDate, status });
  },

  async deleteIntern(id: string | bigint | number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("delete_intern", { id: toNum(id) });
    return http<void>(`/v1/people/interns/${id}`, "DELETE");
  },

  async convertInternToEmployee(id: string | bigint | number): Promise<ConversionResultDto> {
    if (isTauri && !preferHub()) return invoke<ConversionResultDto>("convert_intern_to_employee", { id: toNum(id) });
    return http<ConversionResultDto>(`/v1/people/interns/${id}/convert`, "POST");
  },

  // ── Speculative Compensation ──
  async getSalaryRevisions(): Promise<SalaryRevisionDto[]> {
    if (isTauri && !preferHub()) return invoke<SalaryRevisionDto[]>("get_salary_revisions");
    return http<SalaryRevisionDto[]>("/v1/compensation/revisions", "GET");
  },

  async proposeSalaryRevision(employeeCode: string, newAnnualCtc: number, justification: string): Promise<number> {
    if (isTauri && !preferHub()) return invoke<number>("propose_salary_revision", { employeeCode, newAnnualCtc, justification });
    return http<number>("/v1/compensation/revisions/propose", "POST", { employee_code: employeeCode, new_annual_ctc: newAnnualCtc, justification });
  },

  async executeRevisionReleases(): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("execute_revision_releases");
    return http<void>("/v1/compensation/revisions/release", "POST");
  },

  async getPendingSanctions(): Promise<HikeGateDto[]> {
    if (isTauri && !preferHub()) return invoke<HikeGateDto[]>("get_pending_sanctions");
    return http<HikeGateDto[]>("/v1/compensation/revisions/pending", "GET");
  },

  async sanctionPerformanceHike(revisionId: number, approved: boolean, signatureHash: string | null): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("sanction_performance_hike", { revisionId, approved, signatureHash });
    return http<void>(`/v1/compensation/revisions/${revisionId}/sanction`, "POST", { approved, signature_hash: signatureHash });
  },

  // ── Speculative Expense ──
  async getTravelTrips(): Promise<TravelTripDto[]> {
    if (isTauri && !preferHub()) return invoke<TravelTripDto[]>("get_travel_trips");
    return http<TravelTripDto[]>("/v1/expense/trips", "GET");
  },

  async getExpenseClaims(): Promise<ExpenseClaimDto[]> {
    if (isTauri && !preferHub()) return invoke<ExpenseClaimDto[]>("get_expense_claims");
    return http<ExpenseClaimDto[]>("/v1/expense/claims", "GET");
  },

  async submitTripRequest(purpose: string, destination: string, startDate: string, endDate: string): Promise<number> {
    if (isTauri && !preferHub()) return invoke<number>("submit_trip_request", { purpose, destination, startDate, endDate });
    return http<number>("/v1/expense/trips", "POST", { purpose, destination, start_date: startDate, end_date: endDate });
  },

  async submitExpenseClaim(tripId: number, category: string, amount: number, justification: string): Promise<number> {
    if (isTauri && !preferHub()) return invoke<number>("submit_expense_claim", { tripId, category, amount, justification });
    return http<number>("/v1/expense/claims", "POST", { trip_id: tripId, category, amount, justification });
  },

  async verifyReceiptHash(receiptHash: string): Promise<boolean> {
    if (isTauri && !preferHub()) return invoke<boolean>("verify_receipt_hash", { receiptHash });
    return http<boolean>(`/v1/expense/receipts/verify?hash=${receiptHash}`, "GET");
  },

  async processReimbursement(claimId: number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("process_reimbursement", { claimId });
    return http<void>(`/v1/expense/claims/${claimId}/reimburse`, "POST");
  },

  // ── Speculative Performance ──
  async getPerformanceSnapshots(): Promise<PerformanceCycleDto[]> {
    if (isTauri && !preferHub()) return invoke<PerformanceCycleDto[]>("get_performance_snapshots");
    return http<PerformanceCycleDto[]>("/v1/performance/snapshots", "GET");
  },

  async getKraRecords(employeeId: number): Promise<KraRecordDto[]> {
    if (isTauri && !preferHub()) return invoke<KraRecordDto[]>("get_kra_records", { employeeId });
    return http<KraRecordDto[]>(`/v1/performance/kra/${employeeId}`, "GET");
  },

  async submitKraGrades(kraId: number, score: number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("submit_kra_grades", { kraId, score });
    return http<void>(`/v1/performance/kra/${kraId}/grade`, "POST", { score });
  },

  async finalizeAppraisalRating(employeeId: number, rating: number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("finalize_appraisal_rating", { employeeId, rating });
    return http<void>(`/v1/performance/appraisal/${employeeId}/finalize`, "POST", { rating });
  },

  async getAnonymousFeedbackCohort(): Promise<PeerFeedbackDto[]> {
    if (isTauri && !preferHub()) return invoke<PeerFeedbackDto[]>("get_anonymous_feedback_cohort");
    return http<PeerFeedbackDto[]>("/v1/performance/feedback/cohort", "GET");
  },

  async submitPeerFeedback(employeeId: number, cycleId: number, feedbackText: string, rating: number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("submit_peer_feedback", { employeeId, cycleId, feedbackText, rating });
    return http<void>("/v1/performance/feedback", "POST", { employee_id: employeeId, cycle_id: cycleId, feedback_text: feedbackText, rating });
  },

  // ── Speculative OKR ──
  async getOkrObjectiveTree(): Promise<OkrObjectiveDto[]> {
    if (isTauri && !preferHub()) return invoke<OkrObjectiveDto[]>("get_okr_objective_tree");
    return http<OkrObjectiveDto[]>("/v1/okr/objectives", "GET");
  },

  async getKeyResultDetails(id: number): Promise<OkrKeyResultDto[]> {
    if (isTauri && !preferHub()) return invoke<OkrKeyResultDto[]>("get_key_result_details", { id });
    return http<OkrKeyResultDto[]>(`/v1/okr/kr/${id}`, "GET");
  },

  async getRecentKrCheckins(id: number): Promise<OkrCheckinDto[]> {
    if (isTauri && !preferHub()) return invoke<OkrCheckinDto[]>("get_recent_kr_checkins", { id });
    return http<OkrCheckinDto[]>(`/v1/okr/kr/${id}/checkins`, "GET");
  },

  async createOkrObjective(title: string, weight: number, ownerId: number): Promise<number> {
    if (isTauri && !preferHub()) return invoke<number>("create_okr_objective", { title, weight, ownerId });
    return http<number>("/v1/okr/objectives", "POST", { title, weight, owner_id: ownerId });
  },

  async updateOkrKeyResult(id: number, currentVal: number, targetVal: number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("update_okr_key_result", { id, currentVal, targetVal });
    return http<void>(`/v1/okr/kr/${id}`, "PUT", { current_val: currentVal, target_val: targetVal });
  },

  async registerKrCheckin(id: number, score: number, comment: string): Promise<number> {
    if (isTauri && !preferHub()) return invoke<number>("register_kr_checkin", { id, score, comment });
    return http<number>(`/v1/okr/kr/${id}/checkin`, "POST", { score, comment });
  },

  // ── Speculative LMS ──
  async getCourseCatalog(): Promise<CourseDto[]> {
    if (isTauri && !preferHub()) return invoke<CourseDto[]>("get_course_catalog");
    return http<CourseDto[]>("/v1/lms/courses", "GET");
  },

  async getCourseEnrollments(): Promise<CourseEnrollmentDto[]> {
    if (isTauri && !preferHub()) return invoke<CourseEnrollmentDto[]>("get_course_enrollments");
    return http<CourseEnrollmentDto[]>("/v1/lms/enrollments", "GET");
  },

  async verifyLessonAccessibility(id: number): Promise<boolean> {
    if (isTauri && !preferHub()) return invoke<boolean>("verify_lesson_accessibility", { id });
    return http<boolean>(`/v1/lms/lessons/${id}/accessibility`, "GET");
  },

  async enrollInCourse(id: number): Promise<number> {
    if (isTauri && !preferHub()) return invoke<number>("enroll_in_course", { id });
    return http<number>(`/v1/lms/courses/${id}/enroll`, "POST");
  },

  async updateCourseProgress(id: number, progress: number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("update_course_progress", { id, progress });
    return http<void>(`/v1/lms/enrollments/${id}/progress`, "POST", { progress });
  },

  async completeLesson(id: number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("complete_lesson", { id });
    return http<void>(`/v1/lms/lessons/${id}/complete`, "POST");
  },

  async submitAssessment(courseId: number, score: number): Promise<boolean> {
    if (isTauri && !preferHub()) return invoke<boolean>("submit_assessment", { courseId, score });
    return http<boolean>("/v1/lms/assessments/submit", "POST", { course_id: courseId, score });
  },

  // ── Speculative Engagement ──
  async getActiveSurveys(): Promise<SurveyDto[]> {
    if (isTauri && !preferHub()) return invoke<SurveyDto[]>("get_active_surveys");
    return http<SurveyDto[]>("/v1/engagement/surveys", "GET");
  },

  async getSurveyResponses(surveyId: number): Promise<string[]> {
    if (isTauri) return invoke<string[]>("get_survey_responses", { surveyId });
    return [];
  },

  async getRecognitionFeed(): Promise<PeerRecognitionDto[]> {
    if (isTauri && !preferHub()) return invoke<PeerRecognitionDto[]>("get_recognition_feed");
    return http<PeerRecognitionDto[]>("/v1/engagement/recognition", "GET");
  },

  async submitSurveyResponse(id: number, rating: number, comments: string): Promise<void> {
    if (isTauri) {
      return invoke<void>("submit_survey_response", {
        surveyId: id,
        responseData: JSON.stringify({ rating, comments }),
      });
    }
    return http<void>(`/v1/engagement/surveys/${id}/response`, "POST", { response_data: JSON.stringify({ rating, comments }) });
  },

  async publishPeerRecognition(recipientCode: string, badgeType: string, message: string): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("publish_peer_recognition", { recipientCode, badgeType, message });
    await http<{ status: string }>("/v1/engagement/recognition", "POST", { recipient_code: recipientCode, badge_type: badgeType, message });
  },

  // ── Speculative Helpdesk ──
  async getMyHelpdeskTickets(): Promise<HelpdeskTicketDto[]> {
    if (isTauri && !preferHub()) return invoke<HelpdeskTicketDto[]>("get_my_helpdesk_tickets");
    return http<HelpdeskTicketDto[]>("/v1/helpdesk/tickets", "GET");
  },

  async getTicketThread(id: number): Promise<HelpdeskThreadDto[]> {
    if (isTauri && !preferHub()) return invoke<HelpdeskThreadDto[]>("get_ticket_thread", { ticketId: id });
    return http<HelpdeskThreadDto[]>(`/v1/helpdesk/tickets/${id}/thread`, "GET");
  },

  async getAllIncidentTickets(): Promise<HelpdeskTicketDto[]> {
    if (isTauri && !preferHub()) return invoke<HelpdeskTicketDto[]>("get_all_incident_tickets");
    return http<HelpdeskTicketDto[]>("/v1/helpdesk/tickets/all", "GET");
  },

  async submitHelpdeskTicket(title: string, category: string, isAnonymous: boolean, encryptedPayload: string, slaDeadline: string): Promise<number> {
    if (isTauri && !preferHub()) return invoke<number>("submit_helpdesk_ticket", { title, category, isAnonymous, encryptedPayload, slaDeadline });
    return http<number>("/v1/helpdesk/tickets", "POST", { title, category, is_anonymous: isAnonymous, encrypted_payload: encryptedPayload, sla_deadline: slaDeadline });
  },

  async sendSecureThreadMessage(id: number, messageEncrypted: string): Promise<number> {
    if (isTauri && !preferHub()) return invoke<number>("send_secure_thread_message", { ticketId: id, messageEncrypted });
    return http<number>(`/v1/helpdesk/tickets/${id}/message`, "POST", { message_encrypted: messageEncrypted });
  },

  async updateTicketStatus(id: number, status: string): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("update_ticket_status", { ticketId: id, status });
    return http<void>(`/v1/helpdesk/tickets/${id}/status`, "PUT", { status });
  },

  async assignTicketToOwner(id: number, ownerId: number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("assign_ticket_to_owner", { ticketId: id, ownerId });
    return http<void>(`/v1/helpdesk/tickets/${id}/assign`, "PUT", { owner_id: ownerId });
  },

  // ── Speculative Collaboration ──
  async getCollaborationChannels(): Promise<ChannelDto[]> {
    if (isTauri && !preferHub()) return invoke<ChannelDto[]>("get_collaboration_channels");
    return http<ChannelDto[]>("/v1/collaboration/channels", "GET");
  },

  async getChannelMessages(id: number): Promise<ChannelMessageDto[]> {
    if (isTauri && !preferHub()) return invoke<ChannelMessageDto[]>("get_channel_messages", { channelId: id });
    return http<ChannelMessageDto[]>(`/v1/collaboration/channels/${id}/messages`, "GET");
  },

  async getActiveBroadcasts(): Promise<BroadcastDto[]> {
    if (isTauri && !preferHub()) return invoke<BroadcastDto[]>("get_active_broadcasts");
    return http<BroadcastDto[]>("/v1/collaboration/broadcasts", "GET");
  },

  async getBroadcastReadStats(id: number): Promise<number> {
    if (isTauri && !preferHub()) return invoke<number>("get_broadcast_read_stats", { broadcastId: id });
    return http<number>(`/v1/collaboration/broadcasts/${id}/stats`, "GET");
  },

  async dispatchChannelMessage(id: number, messageEncrypted: string): Promise<number> {
    if (isTauri && !preferHub()) return invoke<number>("dispatch_channel_message", { channelId: id, message: messageEncrypted });
    return http<number>(`/v1/collaboration/channels/${id}/messages`, "POST", { message_encrypted: messageEncrypted });
  },

  async createChannel(name: string, isPrivate: boolean): Promise<number> {
    if (isTauri && !preferHub()) return invoke<number>("create_channel", { name, departmentId: null });
    return http<number>("/v1/collaboration/channels", "POST", { name, is_private: isPrivate });
  },

  async publishBroadcast(title: string, contentEncrypted: string): Promise<number> {
    if (isTauri && !preferHub()) return invoke<number>("publish_broadcast", { title, content: contentEncrypted });
    return http<number>("/v1/collaboration/broadcasts", "POST", { title, content_encrypted: contentEncrypted });
  },

  async markBroadcastAsRead(id: number): Promise<void> {
    if (isTauri && !preferHub()) return invoke<void>("mark_broadcast_as_read", { broadcastId: id });
    return http<void>(`/v1/collaboration/broadcasts/${id}/read`, "POST");
  },

  /** Fire an SMTP smoke-test email through the hub. HR-only. */
  async sendTestEmail(recipient: string): Promise<string> {
    if (isTauri && !preferHub()) return invoke<string>("send_test_email", { recipient });
    const res = await http<{ status: string; recipient: string }>("/v1/admin/test-email", "POST", { recipient });
    return `Test email dispatched to ${res.recipient} ✓`;
  },
};


