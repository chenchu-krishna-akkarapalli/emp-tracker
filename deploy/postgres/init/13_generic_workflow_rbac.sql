-- 13_generic_workflow_rbac.sql
-- Restructures the database to implement standard tree hierarchy and dynamic RBAC engine.
-- Seeding all 7 UI Modules (Groups) and 25 dynamic components per playbook.

BEGIN;

-- 1. Create Core Hierarchy Tables
CREATE TABLE IF NOT EXISTS organizations (
    id BIGSERIAL PRIMARY KEY,
    name VARCHAR(255) NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS branches (
    id BIGSERIAL PRIMARY KEY,
    organization_id BIGINT NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,
    timezone VARCHAR(50) NOT NULL DEFAULT 'UTC',
    location_data JSONB,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS departments (
    id BIGSERIAL PRIMARY KEY,
    branch_id BIGINT NOT NULL REFERENCES branches(id) ON DELETE CASCADE,
    parent_id BIGINT REFERENCES departments(id) ON DELETE SET NULL,
    name VARCHAR(255) NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP
);

-- Re-create / Alter roles table
ALTER TABLE roles ADD COLUMN IF NOT EXISTS department_id BIGINT REFERENCES departments(id) ON DELETE CASCADE;
ALTER TABLE roles ADD COLUMN IF NOT EXISTS rank_level INT NOT NULL DEFAULT 1;

-- Alter employees table to bind to hierarchy
ALTER TABLE employees ADD COLUMN IF NOT EXISTS branch_id BIGINT REFERENCES branches(id) ON DELETE SET NULL;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS department_id BIGINT REFERENCES departments(id) ON DELETE SET NULL;

-- 2. Create Layout & Permission Engine Tables
CREATE TABLE IF NOT EXISTS ui_modules (
    id BIGSERIAL PRIMARY KEY,
    name VARCHAR(100) NOT NULL,
    slug VARCHAR(100) UNIQUE NOT NULL,
    icon VARCHAR(50) NOT NULL,
    display_order INT NOT NULL DEFAULT 0,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS ui_components (
    id BIGSERIAL PRIMARY KEY,
    module_id BIGINT NOT NULL REFERENCES ui_modules(id) ON DELETE CASCADE,
    parent_component_id BIGINT REFERENCES ui_components(id) ON DELETE SET NULL,
    name VARCHAR(100) NOT NULL,
    slug VARCHAR(100) NOT NULL,
    frontend_url VARCHAR(255) NOT NULL,
    component_path VARCHAR(255) NOT NULL,
    display_order INT NOT NULL DEFAULT 0,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT unique_module_component_slug UNIQUE (module_id, slug)
);

CREATE TABLE IF NOT EXISTS permissions (
    id BIGSERIAL PRIMARY KEY,
    component_id BIGINT NOT NULL REFERENCES ui_components(id) ON DELETE CASCADE,
    action VARCHAR(50) NOT NULL, -- 'CREATE', 'READ', 'UPDATE', 'DELETE', 'APPROVE', 'EXECUTE'
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT unique_component_action UNIQUE (component_id, action)
);

CREATE TABLE IF NOT EXISTS role_permissions (
    role_id BIGINT NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_id BIGINT NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_id)
);

-- 3. Default Seeds for the Dynamic Engine
INSERT INTO organizations (id, name) VALUES (1, 'Enterprise Corp') ON CONFLICT DO NOTHING;

INSERT INTO branches (id, organization_id, name, timezone) 
VALUES (1, 1, 'HQ Branch', 'UTC') ON CONFLICT DO NOTHING;

INSERT INTO departments (id, branch_id, parent_id, name)
VALUES (10, 1, NULL, 'Human Resources') ON CONFLICT DO NOTHING;
INSERT INTO departments (id, branch_id, parent_id, name)
VALUES (20, 1, NULL, 'Engineering') ON CONFLICT DO NOTHING;

-- Map roles to departments
UPDATE roles SET department_id = 10, rank_level = 3 WHERE name = 'HR Administrator';
INSERT INTO roles (id, department_id, name, rank_level)
VALUES (102, 20, 'Project Manager', 2) ON CONFLICT DO NOTHING;
INSERT INTO roles (id, department_id, name, rank_level)
VALUES (103, 20, 'Team Lead', 1) ON CONFLICT DO NOTHING;
INSERT INTO roles (id, department_id, name, rank_level, clearance_mask, attendance_mask, leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask)
VALUES (105, 10, 'Executive Director', 4, 15, 1, 15, 1, 15, 15) ON CONFLICT DO NOTHING;

-- Seed UI Modules (Groups)
INSERT INTO ui_modules (id, name, slug, icon, display_order) VALUES
(1, 'People Hub', 'people', 'FolderIcon', 1),
(2, 'Time & Attendance', 'time', 'ClockIcon', 2),
(3, 'Payroll Hub', 'money', 'BanknotesIcon', 3),
(4, 'Growth Hub', 'growth', 'ArrowTrendingUpIcon', 4),
(5, 'Pulse Hub', 'pulse', 'ChatBubbleLeftRightIcon', 5),
(6, 'Intelligence Hub', 'intel', 'CpuChipIcon', 6),
(7, 'Control Center', 'control', 'ShieldCheckIcon', 7)
ON CONFLICT (slug) DO UPDATE SET
    name = excluded.name,
    icon = excluded.icon,
    display_order = excluded.display_order;

-- Seed UI Components (25 views)
INSERT INTO ui_components (id, module_id, parent_component_id, name, slug, frontend_url, component_path, display_order) VALUES
-- People Hub (1)
(11, 1, NULL, 'My Profile', 'profile', '/dashboard/profile', 'core-hr/ProfileView', 1),
(12, 1, NULL, 'Recruitment', 'recruitment', '/dashboard/recruitment', 'recruitment/RecruitmentView', 2),
(13, 1, NULL, 'Onboarding', 'onboarding', '/dashboard/onboarding', 'onboarding/OnboardingView', 3),
(14, 1, NULL, 'Interns', 'interns', '/dashboard/interns', 'interns/InternsView', 4),
(15, 1, NULL, 'Exits', 'exits', '/dashboard/exits', 'exit-offboarding/ExitOffboardingView', 5),
(16, 1, NULL, 'Documents', 'documents', '/dashboard/documents', 'documents/DocumentsView', 6),
-- Time & Attendance (2)
(21, 2, NULL, 'My Attendance', 'attendance', '/dashboard/time/attendance', 'attendance/TimeView', 1),
(22, 2, NULL, 'Live Monitor', 'monitor', '/dashboard/time/monitor', 'attendance/HRLiveMonitor', 2),
(23, 2, NULL, 'My Leave Requests', 'leave', '/dashboard/time/leave', 'leave/LeaveView', 3),
(24, 2, NULL, 'Leave Approvals', 'leave-approvals', '/dashboard/time/leave-approvals', 'leave/HRLeaveApprovals', 4),
(25, 2, NULL, 'Shift Scheduling', 'shifts', '/dashboard/time/shifts', 'shifts/RosterView', 5),
(26, 2, NULL, 'Timesheets', 'timesheets', '/dashboard/time/timesheets', 'timesheets/TimesheetsView', 6),
-- Payroll Hub (3)
(31, 3, NULL, 'Payroll', 'payroll', '/dashboard/payroll', 'payroll/PayrollView', 1),
(32, 3, NULL, 'Salary Planner', 'compensation', '/dashboard/compensation', 'compensation/SalaryRevisionPlanner', 2),
(33, 3, NULL, 'Expense Claimer', 'expense', '/dashboard/expense', 'expense/TravelTripConsole', 3),
(34, 3, NULL, 'Hike Sanction Gate', 'hike-gates', '/dashboard/hike-gates', 'compensation/HikeSanctionGate', 4),
(35, 3, NULL, 'Receipt Verification Vault', 'receipt-vault', '/dashboard/receipt-vault', 'expense/ReceiptVerificationVault', 5),
-- Growth Hub (4)
(41, 4, NULL, 'Goal Appraisals', 'performance', '/dashboard/performance', 'performance/NineBoxMatrixPlot', 1),
(42, 4, NULL, 'OKR Trees', 'okr', '/dashboard/okr', 'okr/OKRTreeExplorer', 2),
(43, 4, NULL, 'LMS Curriculum', 'learning', '/dashboard/learning', 'lms/CurriculumMatrix', 3),
(44, 4, NULL, '360 Feedback', 'feedback-360', '/dashboard/performance/360', 'performance/Anonymous360Feedback', 4),
(45, 4, NULL, 'KR Cascade', 'kr-cascade', '/dashboard/okr/cascade', 'okr/KRCheckinCascade', 5),
(46, 4, NULL, 'Assessment Ticker', 'assessment-ticker', '/dashboard/learning/assessments', 'lms/AssessmentTicker', 6),
-- Pulse Hub (5)
(51, 5, NULL, 'eNPS Surveys', 'engagement', '/dashboard/engagement', 'engagement/PulseSurveyConsole', 1),
(52, 5, NULL, 'Grievance Ticket', 'helpdesk', '/dashboard/helpdesk', 'helpdesk/ConfidentialGrievanceTerminal', 2),
(53, 5, NULL, 'Messages Matrix', 'collaboration', '/dashboard/collaboration', 'collaboration/SanitizedMessagingMatrix', 3),
(54, 5, NULL, 'Peer Recognition Feed', 'recognition-feed', '/dashboard/engagement/feed', 'engagement/PeerRecognitionFeed', 4),
(55, 5, NULL, 'Incident SLA Dashboard', 'sla-dashboard', '/dashboard/helpdesk/sla', 'helpdesk/IncidentSlaDashboard', 5),
(56, 5, NULL, 'Broadcast Monitor', 'broadcast-monitor', '/dashboard/collaboration/broadcasts', 'collaboration/BroadcastReadMonitor', 6),
(57, 5, NULL, 'Metric Variance Radar', 'variance-radar', '/dashboard/analytics/variance', 'analytics/MetricVarianceRadar', 7),
-- Intelligence Hub (6)
(61, 6, NULL, 'Cost HUD', 'ai-monitoring', '/dashboard/ai-monitoring', 'ai-monitoring/AiMonitoringView', 1),
-- Control Center (7)
(71, 7, NULL, 'RBAC Security', 'rbac', '/dashboard/rbac', 'rbac/RbacView', 1),
(72, 7, NULL, 'Automation Rules', 'automation', '/dashboard/automation', 'automation/AutomationView', 2),
(73, 7, NULL, 'Sync Telemetry', 'online-sync', '/dashboard/online-sync', 'online-sync/OnlineSyncView', 3)
ON CONFLICT (module_id, slug) DO UPDATE SET
    name = excluded.name,
    frontend_url = excluded.frontend_url,
    component_path = excluded.component_path,
    display_order = excluded.display_order;

-- Seed CRUD permissions on components
-- 11: My Profile
INSERT INTO permissions (id, component_id, action) VALUES
(111, 11, 'READ'), (112, 11, 'UPDATE') ON CONFLICT DO NOTHING;
-- 12: Recruitment
INSERT INTO permissions (id, component_id, action) VALUES
(121, 12, 'CREATE'), (122, 12, 'READ'), (123, 12, 'UPDATE'), (124, 12, 'DELETE') ON CONFLICT DO NOTHING;
-- 13: Onboarding
INSERT INTO permissions (id, component_id, action) VALUES
(131, 13, 'CREATE'), (132, 13, 'READ'), (133, 13, 'UPDATE'), (134, 13, 'DELETE') ON CONFLICT DO NOTHING;
-- 14: Interns
INSERT INTO permissions (id, component_id, action) VALUES
(141, 14, 'CREATE'), (142, 14, 'READ'), (143, 14, 'UPDATE'), (144, 14, 'DELETE') ON CONFLICT DO NOTHING;
-- 15: Exits
INSERT INTO permissions (id, component_id, action) VALUES
(151, 15, 'CREATE'), (152, 15, 'READ'), (153, 15, 'UPDATE'), (154, 15, 'DELETE') ON CONFLICT DO NOTHING;
-- 16: Documents
INSERT INTO permissions (id, component_id, action) VALUES
(161, 16, 'CREATE'), (162, 16, 'READ'), (163, 16, 'UPDATE'), (164, 16, 'DELETE') ON CONFLICT DO NOTHING;

-- 21: My Attendance
INSERT INTO permissions (id, component_id, action) VALUES
(211, 21, 'CREATE'), (212, 21, 'READ') ON CONFLICT DO NOTHING;
-- 22: Live Monitor
INSERT INTO permissions (id, component_id, action) VALUES
(221, 22, 'READ'), (222, 22, 'UPDATE') ON CONFLICT DO NOTHING;
-- 23: My Leave Requests
INSERT INTO permissions (id, component_id, action) VALUES
(231, 23, 'CREATE'), (232, 23, 'READ') ON CONFLICT DO NOTHING;
-- 24: Leave Approvals
INSERT INTO permissions (id, component_id, action) VALUES
(241, 24, 'READ'), (242, 24, 'APPROVE') ON CONFLICT DO NOTHING;
-- 25: Shift Scheduling
INSERT INTO permissions (id, component_id, action) VALUES
(251, 25, 'CREATE'), (252, 25, 'READ'), (253, 25, 'UPDATE') ON CONFLICT DO NOTHING;
-- 26: Timesheets
INSERT INTO permissions (id, component_id, action) VALUES
(261, 26, 'CREATE'), (262, 26, 'READ'), (263, 26, 'UPDATE') ON CONFLICT DO NOTHING;

-- 31: Payroll
INSERT INTO permissions (id, component_id, action) VALUES
(311, 31, 'CREATE'), (312, 31, 'READ'), (313, 31, 'UPDATE') ON CONFLICT DO NOTHING;
-- 32: Salary Planner
INSERT INTO permissions (id, component_id, action) VALUES
(321, 32, 'CREATE'), (322, 32, 'READ'), (323, 32, 'UPDATE'), (324, 32, 'APPROVE') ON CONFLICT DO NOTHING;
-- 33: Expense Claimer
INSERT INTO permissions (id, component_id, action) VALUES
(331, 33, 'CREATE'), (332, 33, 'READ'), (333, 33, 'UPDATE'), (334, 33, 'APPROVE') ON CONFLICT DO NOTHING;

-- 41: Goal Appraisals
INSERT INTO permissions (id, component_id, action) VALUES
(411, 41, 'CREATE'), (412, 41, 'READ'), (413, 41, 'UPDATE') ON CONFLICT DO NOTHING;
-- 42: OKR Trees
INSERT INTO permissions (id, component_id, action) VALUES
(421, 42, 'CREATE'), (422, 42, 'READ'), (423, 42, 'UPDATE') ON CONFLICT DO NOTHING;
-- 43: LMS Curriculum
INSERT INTO permissions (id, component_id, action) VALUES
(431, 43, 'CREATE'), (432, 43, 'READ'), (433, 43, 'EXECUTE') ON CONFLICT DO NOTHING;

-- 51: eNPS Surveys
INSERT INTO permissions (id, component_id, action) VALUES
(511, 51, 'CREATE'), (512, 51, 'READ') ON CONFLICT DO NOTHING;
-- 52: Grievance Ticket
INSERT INTO permissions (id, component_id, action) VALUES
(521, 52, 'CREATE'), (522, 52, 'READ'), (523, 52, 'UPDATE') ON CONFLICT DO NOTHING;
-- 53: Messages Matrix
INSERT INTO permissions (id, component_id, action) VALUES
(531, 53, 'CREATE'), (532, 53, 'READ') ON CONFLICT DO NOTHING;

-- 61: Cost HUD
INSERT INTO permissions (id, component_id, action) VALUES
(611, 61, 'CREATE'), (612, 61, 'READ') ON CONFLICT DO NOTHING;

-- 71: RBAC Security
INSERT INTO permissions (id, component_id, action) VALUES
(711, 71, 'CREATE'), (712, 71, 'READ'), (713, 71, 'UPDATE'), (714, 71, 'DELETE') ON CONFLICT DO NOTHING;
-- 72: Automation Rules
INSERT INTO permissions (id, component_id, action) VALUES
(721, 72, 'CREATE'), (722, 72, 'READ'), (723, 72, 'UPDATE'), (724, 72, 'DELETE') ON CONFLICT DO NOTHING;
-- 73: Sync Telemetry
INSERT INTO permissions (id, component_id, action) VALUES
(731, 73, 'READ'), (732, 73, 'EXECUTE') ON CONFLICT DO NOTHING;

-- 34: Hike Sanction Gate
INSERT INTO permissions (id, component_id, action) VALUES
(341, 34, 'READ'), (342, 34, 'APPROVE') ON CONFLICT DO NOTHING;
-- 35: Receipt Verification Vault
INSERT INTO permissions (id, component_id, action) VALUES
(351, 35, 'READ'), (352, 35, 'APPROVE') ON CONFLICT DO NOTHING;
-- 44: Anonymous 360 Feedback
INSERT INTO permissions (id, component_id, action) VALUES
(441, 44, 'CREATE'), (442, 44, 'READ') ON CONFLICT DO NOTHING;
-- 45: KR Cascade
INSERT INTO permissions (id, component_id, action) VALUES
(451, 45, 'CREATE'), (452, 45, 'READ') ON CONFLICT DO NOTHING;
-- 46: Assessment Ticker
INSERT INTO permissions (id, component_id, action) VALUES
(461, 46, 'READ'), (462, 46, 'EXECUTE') ON CONFLICT DO NOTHING;
-- 54: Peer Recognition Feed
INSERT INTO permissions (id, component_id, action) VALUES
(541, 54, 'CREATE'), (542, 54, 'READ') ON CONFLICT DO NOTHING;
-- 55: Incident SLA Dashboard
INSERT INTO permissions (id, component_id, action) VALUES
(551, 55, 'READ'), (552, 55, 'UPDATE') ON CONFLICT DO NOTHING;
-- 56: Broadcast Monitor
INSERT INTO permissions (id, component_id, action) VALUES
(561, 56, 'CREATE'), (562, 56, 'READ') ON CONFLICT DO NOTHING;
-- 57: Metric Variance Radar
INSERT INTO permissions (id, component_id, action) VALUES
(571, 57, 'READ') ON CONFLICT DO NOTHING;


-- 4. Grant permissions to roles
-- HR Administrator (101) and Executive Director (105) get all permissions
INSERT INTO role_permissions (role_id, permission_id)
SELECT 101, id FROM permissions ON CONFLICT DO NOTHING;
INSERT INTO role_permissions (role_id, permission_id)
SELECT 105, id FROM permissions ON CONFLICT DO NOTHING;

-- Project Manager (102) gets standard PM permissions
-- Profile (111), Attendance (211, 212), Leave Apply & Approve (231, 232, 241, 242), Shifts (252), Timesheets (261, 262, 263), OKRs, LMS, Messages, Cost HUD (612), etc.
-- Also gets access to Hike Gates, Receipt Vault, 360 Feedback, KR Cascade, Assessment Ticker, Peer Recognition Feed, Incident SLA, Broadcast Monitor, Metric Variance.
INSERT INTO role_permissions (role_id, permission_id) VALUES
(102, 111), (102, 112),
(102, 211), (102, 212), (102, 221),
(102, 231), (102, 232), (102, 241), (102, 242),
(102, 252), (102, 261), (102, 262), (102, 263),
(102, 331), (102, 332), (102, 333), (102, 334),
(102, 411), (102, 412), (102, 413),
(102, 421), (102, 422), (102, 423),
(102, 432), (102, 433),
(102, 512), (102, 531), (102, 532),
(102, 612),
(102, 341), (102, 342),
(102, 351), (102, 352),
(102, 441), (102, 442),
(102, 451), (102, 452),
(102, 461), (102, 462),
(102, 541), (102, 542),
(102, 551), (102, 552),
(102, 561), (102, 562),
(102, 571)
ON CONFLICT DO NOTHING;

-- Team Lead (103) gets standard staff/lead permissions
-- Profile (111), Attendance (211, 212), Leave (231, 232), Shifts (252), Timesheets (261, 262), OKRs, LMS, Messages, etc.
-- Also gets standard growth/feedback checkins.
INSERT INTO role_permissions (role_id, permission_id) VALUES
(103, 111), (103, 112),
(103, 211), (103, 212),
(103, 231), (103, 232),
(103, 252), (103, 261), (103, 262),
(103, 421), (103, 422),
(103, 432), (103, 433),
(103, 531), (103, 532),
(103, 441), (103, 442),
(103, 451), (103, 452),
(103, 461), (103, 462),
(103, 541), (103, 542),
(103, 561), (103, 562)
ON CONFLICT DO NOTHING;

-- 5. Notification inbox (hub is source of truth; desktop caches locally)
CREATE TABLE IF NOT EXISTS notifications (
    id            BIGSERIAL PRIMARY KEY,
    employee_id   BIGINT REFERENCES employees(id) ON DELETE CASCADE,
    branch_id     BIGINT REFERENCES branches(id) ON DELETE CASCADE,
    department_id BIGINT REFERENCES departments(id) ON DELETE CASCADE,
    kind          TEXT NOT NULL CHECK(kind IN ('payslip_released','payroll_approved','tax_reminder','system','leave_applied','leave_approved','leave_rejected','grievance_update','hike_proposed')),
    title         TEXT NOT NULL,
    body          TEXT NOT NULL,
    payload_json  JSONB,
    read_at       TIMESTAMPTZ,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

COMMIT;
