# Role-Based Access Control (RBAC) Relational Database & UI Engine Blueprint

This document defines the complete database schema restructuring plan, relational models, and backend-driven frontend rendering workflows to implement a standardized enterprise tree hierarchy (**Organization → Branch/Location → Department → Role → Employee**). 

The engine architecture detailed below programmatically controls frontend routing, dynamic parent/child sidebar rendering, and granular feature-level CRUD actions based directly on runtime permissions, eliminating hardcoded client-side path structures.

---

## 1. Relational Database Restructuring Schema

To transition your system to a robust, normalized tree structure, execute the structural updates defined by the following database table definitions.

### 1.1 Core Hierarchy Schema

```sql
-- 1. Top-level Organization Identity
CREATE TABLE organizations (
    id BIGSERIAL PRIMARY KEY,
    name VARCHAR(255) NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP
);

-- 2. Physical / Geographical Operating Entity Boundaries
CREATE TABLE branches (
    id BIGSERIAL PRIMARY KEY,
    organization_id BIGINT NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,
    timezone VARCHAR(50) NOT NULL DEFAULT 'UTC',
    location_data JSONB, -- Stores metadata like region code, operational flags
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP
);

-- 3. Functional Business Divisions (Supports Multi-level Nesting via Parent Self-Reference)
CREATE TABLE departments (
    id BIGSERIAL PRIMARY KEY,
    branch_id BIGINT NOT NULL REFERENCES branches(id) ON DELETE CASCADE,
    parent_id BIGINT REFERENCES departments(id) ON DELETE SET NULL, -- Self-reference for sub-departments
    name VARCHAR(255) NOT NULL,
    department_head_id BIGINT, -- Self-referencing relationship populated after employees are created
    budget_limit NUMERIC(14,2) NOT NULL DEFAULT 0.00,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP
);

-- 4. Permission Standardization Anchor Mapping to Functional Units
CREATE TABLE roles (
    id BIGSERIAL PRIMARY KEY,
    department_id BIGINT REFERENCES departments(id) ON DELETE CASCADE,
    parent_role_id BIGINT REFERENCES roles(id) ON DELETE SET NULL, -- Hierarchical role permission flow
    name VARCHAR(255) NOT NULL UNIQUE, -- e.g., 'HR Administrator', 'Project Manager', 'Team Lead'
    description TEXT NOT NULL DEFAULT '',
    is_system BOOLEAN NOT NULL DEFAULT false,
    rank_level INT NOT NULL DEFAULT 1, -- Programmatic depth ranking for workflow escalations
    clearance_mask BIGINT NOT NULL DEFAULT 0,
    attendance_mask BIGINT NOT NULL DEFAULT 0,
    leave_clearance_mask BIGINT NOT NULL DEFAULT 0,
    shift_clearance_mask BIGINT NOT NULL DEFAULT 0,
    timesheet_clearance_mask BIGINT NOT NULL DEFAULT 0,
    payroll_clearance_mask BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP
);

-- 5. Unified System Employee Profile Records Linked to Target Context
CREATE TABLE employees (
    id BIGSERIAL PRIMARY KEY,
    employee_code VARCHAR(50) UNIQUE NOT NULL,
    full_name VARCHAR(120) NOT NULL,
    email VARCHAR(255) UNIQUE NOT NULL,
    branch_id BIGINT REFERENCES branches(id) ON DELETE SET NULL,
    department_id BIGINT REFERENCES departments(id) ON DELETE SET NULL,
    role_id BIGINT REFERENCES roles(id) ON DELETE SET NULL,
    status VARCHAR(50) NOT NULL DEFAULT 'active', -- 'active', 'terminated', 'suspended'
    password_hash VARCHAR(255),
    clearance_mask BIGINT NOT NULL DEFAULT 1,
    attendance_mask BIGINT NOT NULL DEFAULT 1,
    leave_clearance_mask BIGINT NOT NULL DEFAULT 3,
    shift_clearance_mask BIGINT NOT NULL DEFAULT 1,
    timesheet_clearance_mask BIGINT NOT NULL DEFAULT 1,
    payroll_clearance_mask BIGINT NOT NULL DEFAULT 1,
    current_performance_rating NUMERIC(3,2) DEFAULT 0.00,
    current_salary_id BIGINT, -- Linked to latest active employee_salaries(id)
    active_trip_id BIGINT, -- Linked to active travel_trips(id)
    ai_budget_limit NUMERIC(12,2) NOT NULL DEFAULT 50.00,
    ai_model_tier TEXT NOT NULL DEFAULT 'standard',
    ai_float_enabled INTEGER NOT NULL DEFAULT 1,
    ai_float_opacity NUMERIC(3,2) NOT NULL DEFAULT 0.85,
    ai_tray_enabled INTEGER NOT NULL DEFAULT 1,
    ai_hover_details INTEGER NOT NULL DEFAULT 1,
    ai_alert_threshold NUMERIC(12,2) NOT NULL DEFAULT 5.00,
    ai_sound_enabled INTEGER NOT NULL DEFAULT 1,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP
);

-- Set department_head_id foreign key constraint now that employees table is defined
ALTER TABLE departments ADD CONSTRAINT fk_departments_head FOREIGN KEY (department_head_id) REFERENCES employees(id) ON DELETE SET NULL;
```

### 1.2 Layout & Permission Management Engine

```sql
-- 6. High-Level Modular UI Groupings (Main Sidebar Headings)
CREATE TABLE ui_modules (
    id BIGSERIAL PRIMARY KEY,
    name VARCHAR(100) NOT NULL, -- e.g., 'Project Hub', 'Time & Attendance'
    slug VARCHAR(100) UNIQUE NOT NULL, -- e.g., 'projects', 'attendance'
    icon VARCHAR(50) NOT NULL, -- String value matching UI asset mapping library keys (e.g., 'FolderIcon')
    display_order INT NOT NULL DEFAULT 0,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP
);

-- 7. Specific Component Views & Dynamic Frontend Routes (Child Sidebar Items)
CREATE TABLE ui_components (
    id BIGSERIAL PRIMARY KEY,
    module_id BIGINT NOT NULL REFERENCES ui_modules(id) ON DELETE CASCADE,
    parent_component_id BIGINT REFERENCES ui_components(id) ON DELETE SET NULL, -- Self-reference for multi-nested sidebar paths
    name VARCHAR(100) NOT NULL, -- e.g., 'My Leave History', 'My Tasks'
    slug VARCHAR(100) NOT NULL, -- e.g., 'leave-history', 'tasks'
    frontend_url VARCHAR(255) NOT NULL, -- Auto-generated paths like '/dashboard/projects/tasks'
    component_path VARCHAR(255) NOT NULL, -- Exact internal source code build map (e.g., 'views/projects/MyTasks')
    display_order INT NOT NULL DEFAULT 0,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT unique_module_component_slug UNIQUE (module_id, slug)
);

-- 8. Granular Actionable System Operation Types Linked to Component Resources
CREATE TABLE permissions (
    id BIGSERIAL PRIMARY KEY,
    component_id BIGINT NOT NULL REFERENCES ui_components(id) ON DELETE CASCADE,
    action VARCHAR(50) NOT NULL, -- 'CREATE', 'READ', 'UPDATE', 'DELETE', 'APPROVE', 'EXECUTE'
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT unique_component_action UNIQUE (component_id, action)
);

-- 9. Complete Matrix Linking Specific System Actions Directly to Identity Roles
CREATE TABLE role_permissions (
    role_id BIGINT NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_id BIGINT NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_id)
);

-- 10. Attendance Logs
CREATE TABLE attendance_logs (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    timestamp TIMESTAMPTZ NOT NULL DEFAULT now(),
    punch_type VARCHAR(10) NOT NULL CHECK(punch_type IN ('IN', 'OUT')),
    device_fingerprint TEXT NOT NULL,
    latitude DOUBLE PRECISION,
    longitude DOUBLE PRECISION,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 11. Punch Queue (Local offline punch queue status)
CREATE TABLE punch_queue (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    punch_type VARCHAR(10) NOT NULL,
    local_timestamp TIMESTAMPTZ NOT NULL,
    sync_status VARCHAR(20) NOT NULL DEFAULT 'PENDING' CHECK(sync_status IN ('PENDING', 'SYNCED', 'FAILED')),
    signature TEXT NOT NULL, -- Cryptographic signature verify punch timestamp
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 12. Leave Balances (Tenure-based accruals)
CREATE TABLE leave_balances (
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    leave_type VARCHAR(50) NOT NULL CHECK(leave_type IN ('CasualLeave', 'SickLeave', 'EarnedLeave', 'LossOfPay')),
    balance REAL NOT NULL DEFAULT 0.0,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY(employee_id, leave_type)
);

-- 13. Leave Requests
CREATE TABLE leave_requests (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    leave_type VARCHAR(50) NOT NULL CHECK(leave_type IN ('CasualLeave', 'SickLeave', 'EarnedLeave', 'LossOfPay')),
    start_date DATE NOT NULL,
    end_date DATE NOT NULL,
    days REAL NOT NULL,
    loss_of_pay_days REAL NOT NULL DEFAULT 0.0,
    status VARCHAR(50) NOT NULL CHECK(status IN ('Draft', 'PendingManager', 'Approved', 'Rejected')),
    reason TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 14. Shift Templates
CREATE TABLE shift_templates (
    id BIGSERIAL PRIMARY KEY,
    name VARCHAR(100) NOT NULL UNIQUE,
    slot_mask BIGINT NOT NULL,
    color VARCHAR(50) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 15. Rota Assignments
CREATE TABLE rota_assignments (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    shift_id BIGINT REFERENCES shift_templates(id) ON DELETE SET NULL,
    date_string VARCHAR(10) NOT NULL CHECK(length(date_string) = 10),
    slot_mask BIGINT NOT NULL,
    override_conflict INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(employee_id, date_string)
);

-- 16. Projects
CREATE TABLE projects (
    id BIGSERIAL PRIMARY KEY,
    name VARCHAR(255) NOT NULL UNIQUE,
    customer_name VARCHAR(255) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 17. Project Tasks
CREATE TABLE project_tasks (
    id BIGSERIAL PRIMARY KEY,
    project_id BIGINT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,
    is_billable INTEGER NOT NULL DEFAULT 1,
    billing_rate DOUBLE PRECISION NOT NULL DEFAULT 0.0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(project_id, name)
);

-- 18. Project Allocations
CREATE TABLE project_allocations (
    project_id BIGINT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    PRIMARY KEY(project_id, employee_id)
);

-- 19. Timesheet Entries
CREATE TABLE timesheet_entries (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    task_id BIGINT NOT NULL REFERENCES project_tasks(id) ON DELETE CASCADE,
    date_string VARCHAR(10) NOT NULL CHECK(length(date_string) = 10),
    hours DOUBLE PRECISION NOT NULL CHECK(hours > 0.0 AND hours <= 24.0),
    notes TEXT,
    status VARCHAR(50) NOT NULL DEFAULT 'draft' CHECK(status IN ('draft', 'submitted', 'approved', 'rejected')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(employee_id, task_id, date_string)
);

-- 20. Employee Salaries (CTC assignments)
CREATE TABLE employee_salaries (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    structure_id BIGINT NOT NULL, -- references salary_structures(id)
    annual_ctc NUMERIC(14,4) NOT NULL DEFAULT 0,
    effective_from DATE NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(employee_id, effective_from)
);

-- Set current_salary_id constraint on employees
ALTER TABLE employees ADD CONSTRAINT fk_employees_salary FOREIGN KEY (current_salary_id) REFERENCES employee_salaries(id) ON DELETE SET NULL;

-- 21. Salary Structure templates
CREATE TABLE salary_structures (
    id BIGSERIAL PRIMARY KEY,
    name VARCHAR(255) NOT NULL UNIQUE,
    basic_pct NUMERIC(5,4) NOT NULL DEFAULT 0.40,
    hra_pct NUMERIC(5,4) NOT NULL DEFAULT 0.20,
    special_pct NUMERIC(5,4) NOT NULL DEFAULT 0.30,
    pt_monthly NUMERIC(10,2) NOT NULL DEFAULT 200.00,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Add foreign key reference to employee_salaries structure_id
ALTER TABLE employee_salaries ADD CONSTRAINT fk_employee_salaries_structure FOREIGN KEY (structure_id) REFERENCES salary_structures(id);

-- 22. Payroll Periods
CREATE TABLE payroll_periods (
    id BIGSERIAL PRIMARY KEY,
    period_label VARCHAR(100) NOT NULL UNIQUE,
    start_date DATE NOT NULL,
    end_date DATE NOT NULL,
    process_mode VARCHAR(50) NOT NULL DEFAULT 'auto' CHECK(process_mode IN ('auto','manual','hybrid')),
    status VARCHAR(50) NOT NULL DEFAULT 'draft' CHECK(status IN ('draft','processing','review','approved','releasing','paid')),
    readiness_checked_at TIMESTAMPTZ,
    auto_release_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 23. Payroll Entries
CREATE TABLE payroll_entries (
    id BIGSERIAL PRIMARY KEY,
    period_id BIGINT NOT NULL REFERENCES payroll_periods(id) ON DELETE CASCADE,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    gross_salary NUMERIC(14,4) NOT NULL DEFAULT 0,
    basic_pay NUMERIC(14,4) NOT NULL DEFAULT 0,
    hra NUMERIC(14,4) NOT NULL DEFAULT 0,
    special_allowance NUMERIC(14,4) NOT NULL DEFAULT 0,
    lop_days NUMERIC(6,2) NOT NULL DEFAULT 0,
    lop_deduction NUMERIC(14,4) NOT NULL DEFAULT 0,
    pf_employee NUMERIC(14,4) NOT NULL DEFAULT 0,
    esi_employee NUMERIC(14,4) NOT NULL DEFAULT 0,
    pt NUMERIC(14,4) NOT NULL DEFAULT 0,
    tds NUMERIC(14,4) NOT NULL DEFAULT 0,
    net_salary NUMERIC(14,4) NOT NULL DEFAULT 0,
    prev_net_salary NUMERIC(14,4),
    variance_pct NUMERIC(8,4),
    anomaly_flags TEXT NOT NULL DEFAULT '',
    readiness_score INTEGER NOT NULL DEFAULT 0,
    status VARCHAR(50) NOT NULL DEFAULT 'draft' CHECK(status IN ('draft','reviewed','approved','paid')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(period_id, employee_id)
);

-- 24. Payroll Entry Adjustments (Audit ledger)
CREATE TABLE payroll_entry_adjustments (
    id BIGSERIAL PRIMARY KEY,
    entry_id BIGINT NOT NULL REFERENCES payroll_entries(id) ON DELETE CASCADE,
    adjusted_by BIGINT NOT NULL REFERENCES employees(id),
    field_name VARCHAR(255) NOT NULL,
    old_value NUMERIC(14,4) NOT NULL,
    new_value NUMERIC(14,4) NOT NULL,
    justification TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 25. Payslip Releases
CREATE TABLE payslip_releases (
    id BIGSERIAL PRIMARY KEY,
    period_id BIGINT NOT NULL REFERENCES payroll_periods(id) ON DELETE CASCADE,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    released_by BIGINT NOT NULL REFERENCES employees(id),
    released_at TIMESTAMPTZ,
    scheduled_at TIMESTAMPTZ,
    status VARCHAR(50) NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','scheduled','released')),
    UNIQUE(period_id, employee_id)
);

-- 26. Tax Declarations
CREATE TABLE tax_declarations (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    fiscal_year VARCHAR(50) NOT NULL,
    section_80c NUMERIC(14,4) NOT NULL DEFAULT 0,
    section_80d NUMERIC(14,4) NOT NULL DEFAULT 0,
    hra_exemption NUMERIC(14,4) NOT NULL DEFAULT 0,
    declared_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(employee_id, fiscal_year)
);

-- 27. Notifications (System alert hub with tree broadcast capability)
CREATE TABLE notifications (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT REFERENCES employees(id) ON DELETE CASCADE, -- Target individual employee
    branch_id BIGINT REFERENCES branches(id) ON DELETE CASCADE, -- Target entire branch
    department_id BIGINT REFERENCES departments(id) ON DELETE CASCADE, -- Target entire department
    kind VARCHAR(50) NOT NULL CHECK(kind IN ('payslip_released','payroll_approved','tax_reminder','system','leave_applied','leave_approved','leave_rejected','grievance_update','hike_proposed')),
    title VARCHAR(255) NOT NULL,
    body TEXT NOT NULL,
    payload_json JSONB,
    read_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 28. Email Log (SMTP Communications Ledger)
CREATE TABLE email_log (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT REFERENCES employees(id) ON DELETE SET NULL,
    recipient_email VARCHAR(255) NOT NULL,
    subject VARCHAR(255) NOT NULL,
    kind VARCHAR(100) NOT NULL,
    status VARCHAR(50) NOT NULL DEFAULT 'queued' CHECK(status IN ('queued','sent','failed')),
    error_msg TEXT,
    sent_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 29. AI Usage Telemetry
CREATE TABLE ai_usage_telemetry (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    model_name VARCHAR(100) NOT NULL,
    token_input BIGINT NOT NULL,
    token_output BIGINT NOT NULL,
    cost NUMERIC(14,6) NOT NULL,
    context TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 30. AI Session Windows
CREATE TABLE ai_session_windows (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    session_start TIMESTAMPTZ NOT NULL,
    session_end TIMESTAMPTZ NOT NULL,
    budget_consumed NUMERIC(12,4) NOT NULL DEFAULT 0.0,
    is_active INTEGER NOT NULL DEFAULT 1
);

-- 31. Secure Documents
CREATE TABLE secure_documents (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    title VARCHAR(255) NOT NULL,
    document_type VARCHAR(50) NOT NULL CHECK(document_type IN ('Policy', 'Contract', 'Tax_ID')),
    file_hash VARCHAR(255) NOT NULL,
    signature TEXT,
    signed_at TIMESTAMPTZ,
    status VARCHAR(50) NOT NULL DEFAULT 'Draft' CHECK(status IN ('Draft', 'Signed', 'Locked')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 32. Candidates
CREATE TABLE candidates (
    id BIGSERIAL PRIMARY KEY,
    name VARCHAR(255) NOT NULL,
    email VARCHAR(255) NOT NULL UNIQUE,
    onboarding_stage VARCHAR(50) NOT NULL CHECK(onboarding_stage IN ('Sourced', 'PreOnboarding', 'Converted')),
    mapped_equipment TEXT NOT NULL DEFAULT '[]',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 33. Onboarding Tasks
CREATE TABLE onboarding_tasks (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    task_name VARCHAR(255) NOT NULL,
    department_mask INTEGER NOT NULL,
    status VARCHAR(50) NOT NULL CHECK(status IN ('Blocked', 'Pending', 'Completed')),
    dependency_id BIGINT REFERENCES onboarding_tasks(id) ON DELETE SET NULL,
    document_id BIGINT REFERENCES secure_documents(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 34. Exit Requests
CREATE TABLE exit_requests (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL UNIQUE REFERENCES employees(id) ON DELETE CASCADE,
    category VARCHAR(50) NOT NULL CHECK(category IN ('Resignation', 'Termination', 'Deceased')),
    reason TEXT NOT NULL,
    last_working_day VARCHAR(10) NOT NULL,
    status VARCHAR(50) NOT NULL CHECK(status IN ('Draft', 'PendingClearance', 'Approved', 'Rejected')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 35. Exit Clearances
CREATE TABLE exit_clearances (
    id BIGSERIAL PRIMARY KEY,
    exit_request_id BIGINT NOT NULL REFERENCES exit_requests(id) ON DELETE CASCADE,
    department VARCHAR(50) NOT NULL CHECK(department IN ('IT', 'Finance', 'HR', 'Operations')),
    signed_off_by BIGINT REFERENCES employees(id) ON DELETE SET NULL,
    signed_off_at TIMESTAMPTZ,
    status VARCHAR(50) NOT NULL DEFAULT 'Pending' CHECK(status IN ('Pending', 'Completed')),
    UNIQUE(exit_request_id, department)
);

-- 36. Interns
CREATE TABLE interns (
    id BIGSERIAL PRIMARY KEY,
    name VARCHAR(255) NOT NULL,
    email VARCHAR(255) NOT NULL UNIQUE,
    start_date VARCHAR(10) NOT NULL,
    end_date VARCHAR(10) NOT NULL,
    status VARCHAR(50) NOT NULL DEFAULT 'Interning' CHECK(status IN ('Interning', 'Converted', 'Extended', 'Terminated')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 37. Login Device Logs
CREATE TABLE login_device_logs (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    session_id VARCHAR(255) NOT NULL,
    os VARCHAR(100) NOT NULL,
    cpu VARCHAR(100) NOT NULL,
    ram VARCHAR(50) NOT NULL,
    ip_address VARCHAR(100) NOT NULL,
    latitude DOUBLE PRECISION,
    longitude DOUBLE PRECISION,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 38. Salary Revisions (Compensation Module)
CREATE TABLE salary_revisions (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    old_salary_id BIGINT REFERENCES employee_salaries(id) ON DELETE SET NULL,
    new_annual_ctc NUMERIC(14,4) NOT NULL,
    proposed_by BIGINT NOT NULL REFERENCES employees(id),
    status VARCHAR(50) NOT NULL DEFAULT 'Draft' CHECK(status IN ('Draft', 'Pending', 'Sanctioned', 'Rejected')),
    justification TEXT NOT NULL,
    sanctioned_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 39. Hike Gates (Compensation Multi-manager approval flow)
CREATE TABLE hike_gates (
    id BIGSERIAL PRIMARY KEY,
    revision_id BIGINT NOT NULL REFERENCES salary_revisions(id) ON DELETE CASCADE,
    manager_id BIGINT NOT NULL REFERENCES employees(id),
    rank_level INTEGER NOT NULL,
    approved BOOLEAN NOT NULL DEFAULT false,
    signature_hash VARCHAR(255),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(revision_id, manager_id)
);

-- 40. Travel Trips (Expense Module)
CREATE TABLE travel_trips (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    purpose TEXT NOT NULL,
    destination VARCHAR(255) NOT NULL,
    start_date DATE NOT NULL,
    end_date DATE NOT NULL,
    status VARCHAR(50) NOT NULL DEFAULT 'Draft' CHECK(status IN ('Draft', 'Approved', 'Closed')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Set active_trip_id constraint on employees
ALTER TABLE employees ADD CONSTRAINT fk_employees_trip FOREIGN KEY (active_trip_id) REFERENCES travel_trips(id) ON DELETE SET NULL;

-- 41. Expense Claims (Expense Module)
CREATE TABLE expense_claims (
    id BIGSERIAL PRIMARY KEY,
    trip_id BIGINT REFERENCES travel_trips(id) ON DELETE SET NULL,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    category VARCHAR(100) NOT NULL CHECK(category IN ('Travel', 'Lodging', 'Meals', 'Incidentals')),
    amount NUMERIC(14,4) NOT NULL,
    currency VARCHAR(10) NOT NULL DEFAULT 'USD',
    receipt_file_hash VARCHAR(255) NOT NULL,
    compliance_status VARCHAR(50) NOT NULL DEFAULT 'Compliant' CHECK(compliance_status IN ('Compliant', 'ViolationFlagged')),
    justification TEXT,
    reimbursed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 42. Performance Cycles (Performance Module)
CREATE TABLE performance_cycles (
    id BIGSERIAL PRIMARY KEY,
    name VARCHAR(255) NOT NULL,
    start_date DATE NOT NULL,
    end_date DATE NOT NULL,
    status VARCHAR(50) NOT NULL DEFAULT 'Active' CHECK(status IN ('Active', 'Closed')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 43. KRA Records (Performance Module)
CREATE TABLE kra_records (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    cycle_id BIGINT NOT NULL REFERENCES performance_cycles(id) ON DELETE CASCADE,
    title VARCHAR(255) NOT NULL,
    weight NUMERIC(5,2) NOT NULL CHECK (weight > 0.0 AND weight <= 100.0), -- percent weight
    score NUMERIC(3,2), -- performance score e.g. out of 5.00
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 44. Peer Feedback (Performance Module - scrubbed for anonymity)
CREATE TABLE peer_feedback (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE, -- feedback target
    cycle_id BIGINT NOT NULL REFERENCES performance_cycles(id) ON DELETE CASCADE,
    feedback_scrambled TEXT NOT NULL,
    rating NUMERIC(3,2) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 45. OKR Objectives (OKR Module)
CREATE TABLE okr_objectives (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT REFERENCES employees(id) ON DELETE CASCADE, -- personal objective
    department_id BIGINT REFERENCES departments(id) ON DELETE CASCADE, -- department objective
    title VARCHAR(255) NOT NULL,
    target_year INTEGER NOT NULL,
    target_quarter INTEGER NOT NULL CHECK (target_quarter BETWEEN 1 AND 4),
    progress NUMERIC(5,2) NOT NULL DEFAULT 0.00 CHECK (progress BETWEEN 0.00 AND 100.00),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 46. OKR Key Results (OKR Module)
CREATE TABLE okr_key_results (
    id BIGSERIAL PRIMARY KEY,
    objective_id BIGINT NOT NULL REFERENCES okr_objectives(id) ON DELETE CASCADE,
    title VARCHAR(255) NOT NULL,
    start_value NUMERIC(14,4) NOT NULL DEFAULT 0.00,
    target_value NUMERIC(14,4) NOT NULL,
    current_value NUMERIC(14,4) NOT NULL DEFAULT 0.00,
    weight NUMERIC(5,2) NOT NULL DEFAULT 100.00,
    progress NUMERIC(5,2) NOT NULL DEFAULT 0.00 CHECK (progress BETWEEN 0.00 AND 100.00),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 47. OKR Checkins (OKR Module)
CREATE TABLE okr_checkins (
    id BIGSERIAL PRIMARY KEY,
    kr_id BIGINT NOT NULL REFERENCES okr_key_results(id) ON DELETE CASCADE,
    checked_in_by BIGINT NOT NULL REFERENCES employees(id),
    value NUMERIC(14,4) NOT NULL,
    notes TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 48. Courses (LMS Module)
CREATE TABLE courses (
    id BIGSERIAL PRIMARY KEY,
    title VARCHAR(255) NOT NULL,
    description TEXT,
    difficulty VARCHAR(50) NOT NULL DEFAULT 'Beginner' CHECK(difficulty IN ('Beginner', 'Intermediate', 'Advanced')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 49. Course Lessons (LMS Module)
CREATE TABLE course_lessons (
    id BIGSERIAL PRIMARY KEY,
    course_id BIGINT NOT NULL REFERENCES courses(id) ON DELETE CASCADE,
    title VARCHAR(255) NOT NULL,
    content_url VARCHAR(255) NOT NULL,
    display_order INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 50. Course Enrollments (LMS Module)
CREATE TABLE course_enrollments (
    id BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    course_id BIGINT NOT NULL REFERENCES courses(id) ON DELETE CASCADE,
    progress NUMERIC(5,2) NOT NULL DEFAULT 0.00 CHECK (progress BETWEEN 0.00 AND 100.00),
    status VARCHAR(50) NOT NULL DEFAULT 'Enrolled' CHECK(status IN ('Enrolled', 'InProgress', 'Completed')),
    completed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 51. Surveys (Engagement Module)
CREATE TABLE surveys (
    id BIGSERIAL PRIMARY KEY,
    title VARCHAR(255) NOT NULL,
    active_until TIMESTAMPTZ NOT NULL,
    min_cohort_size INTEGER NOT NULL DEFAULT 5, -- Anonymity threshold
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 52. Survey Responses (Engagement Module - Anonymous response ledger)
CREATE TABLE survey_responses (
    id BIGSERIAL PRIMARY KEY,
    survey_id BIGINT NOT NULL REFERENCES surveys(id) ON DELETE CASCADE,
    response_data JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
    -- Note: No employee_id column to guarantee absolute anonymity
);

-- 53. Peer Recognitions (Engagement Module)
CREATE TABLE peer_recognitions (
    id BIGSERIAL PRIMARY KEY,
    sender_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    recipient_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    badge_type VARCHAR(100) NOT NULL,
    message TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 54. Helpdesk Tickets (Grievance/Ticketing Module)
CREATE TABLE helpdesk_tickets (
    id BIGSERIAL PRIMARY KEY,
    title VARCHAR(255) NOT NULL,
    category VARCHAR(100) NOT NULL,
    status VARCHAR(50) NOT NULL DEFAULT 'Open' CHECK(status IN ('Open', 'InProgress', 'Resolved', 'Closed')),
    sla_deadline TIMESTAMPTZ NOT NULL,
    is_anonymous BOOLEAN NOT NULL DEFAULT false,
    encrypted_payload TEXT NOT NULL, -- Grievance content encrypted client-side
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 55. Helpdesk Threads (Grievance/Ticketing Module threads)
CREATE TABLE helpdesk_threads (
    id BIGSERIAL PRIMARY KEY,
    ticket_id BIGINT NOT NULL REFERENCES helpdesk_tickets(id) ON DELETE CASCADE,
    sender_id BIGINT, -- NULL if anonymous user message
    message_encrypted TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 56. Channels (Collaboration Module)
CREATE TABLE channels (
    id BIGSERIAL PRIMARY KEY,
    name VARCHAR(100) NOT NULL,
    department_id BIGINT REFERENCES departments(id) ON DELETE CASCADE, -- department-scoped channel
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 57. Channel Messages (Collaboration Module)
CREATE TABLE channel_messages (
    id BIGSERIAL PRIMARY KEY,
    channel_id BIGINT NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    sender_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    message_sanitized TEXT NOT NULL, -- Censored/scrubbed corporate messages
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 58. Broadcasts (Collaboration Module priority communications)
CREATE TABLE broadcasts (
    id BIGSERIAL PRIMARY KEY,
    sender_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    title VARCHAR(255) NOT NULL,
    content TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- 59. Broadcast Reads (Collaboration Module mandatory read monitors)
CREATE TABLE broadcast_reads (
    broadcast_id BIGINT NOT NULL REFERENCES broadcasts(id) ON DELETE CASCADE,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    read_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (broadcast_id, employee_id)
);
```

---

## 2. Dynamic Component & Route Core Payload Matrix

By applying this generalized design schema, all explicit operational target components are generated dynamically out of database indices instead of relying on manually declared router arrays in client files.

| UI Module (Slug) | Component Name (Slug) | Route Endpoint Pattern | Component Path in Registry |
| :--- | :--- | :--- | :--- |
| **People Hub** (`people`) | My Profile (`profile`) | `/dashboard/profile` | `core-hr/ProfileView` |
| **People Hub** (`people`) | Recruitment (`recruitment`) | `/dashboard/recruitment` | `recruitment/RecruitmentView` |
| **People Hub** (`people`) | Onboarding (`onboarding`) | `/dashboard/onboarding` | `onboarding/OnboardingView` |
| **People Hub** (`people`) | Interns (`interns`) | `/dashboard/interns` | `interns/InternsView` |
| **People Hub** (`people`) | Exits (`exits`) | `/dashboard/exits` | `exit-offboarding/ExitOffboardingView` |
| **People Hub** (`people`) | Documents (`documents`) | `/dashboard/documents` | `documents/DocumentsView` |
| **Time & Attendance** (`time`) | My Attendance (`attendance`) | `/dashboard/time/attendance` | `attendance/TimeView` |
| **Time & Attendance** (`time`) | Live Monitor (`monitor`) | `/dashboard/time/monitor` | `attendance/HRLiveMonitor` |
| **Time & Attendance** (`time`) | My Leave Requests (`leave`) | `/dashboard/time/leave` | `leave/LeaveView` |
| **Time & Attendance** (`time`) | Leave Approvals (`leave-approvals`) | `/dashboard/time/leave-approvals` | `leave/HRLeaveApprovals` |
| **Time & Attendance** (`time`) | Shift Scheduling (`shifts`) | `/dashboard/time/shifts` | `shifts/RosterView` |
| **Time & Attendance** (`time`) | Timesheets (`timesheets`) | `/dashboard/time/timesheets` | `timesheets/TimesheetsView` |
| **Payroll Hub** (`money`) | Payroll (`payroll`) | `/dashboard/payroll` | `payroll/PayrollView` |
| **Payroll Hub** (`money`) | Salary Planner (`compensation`) | `/dashboard/compensation` | `compensation/SalaryRevisionPlanner` |
| **Payroll Hub** (`money`) | Expense Claimer (`expense`) | `/dashboard/expense` | `expense/TravelTripConsole` |
| **Growth Hub** (`growth`) | Goal Appraisals (`performance`) | `/dashboard/performance` | `performance/NineBoxMatrixPlot` |
| **Growth Hub** (`growth`) | OKR Trees (`okr`) | `/dashboard/okr` | `okr/OKRTreeExplorer` |
| **Growth Hub** (`growth`) | LMS Curriculum (`learning`) | `/dashboard/learning` | `lms/CurriculumMatrix` |
| **Pulse Hub** (`pulse`) | eNPS Surveys (`engagement`) | `/dashboard/engagement` | `engagement/PulseSurveyConsole` |
| **Pulse Hub** (`pulse`) | Grievance Ticket (`helpdesk`) | `/dashboard/helpdesk` | `helpdesk/ConfidentialGrievanceTerminal` |
| **Pulse Hub** (`pulse`) | Messages Matrix (`collaboration`) | `/dashboard/collaboration` | `collaboration/SanitizedMessagingMatrix` |
| **Control Center** (`control`) | RBAC Security (`rbac`) | `/dashboard/rbac` | `rbac/RbacView` |
| **Control Center** (`control`) | Automation Rules (`automation`) | `/dashboard/automation` | `automation/AutomationView` |
| **Control Center** (`control`) | Sync Telemetry (`online-sync`) | `/dashboard/online-sync` | `online-sync/OnlineSyncView` |
| **Intelligence Hub** (`intel`) | Cost HUD (`ai-monitoring`) | `/dashboard/ai-monitoring` | `ai-monitoring/AiMonitoringView` |

---

## 3. Handshake Plan: Backend Generation to Frontend Layout Rendering

### 3.1 Step 1: Session Initialization & JSON Schema Handshake
When an employee successfully authenticates, the server evaluates the individual's structural position context and runs a recursive tree query across `ui_modules`, `ui_components`, and `role_permissions`. 

The response engine forms a consolidated permission manifest payload (`SessionDto`) returned immediately to the client application environment:

```json
{
  "employee_id": 1000,
  "employee_code": "EMP-1000",
  "full_name": "Asha HR Administrator",
  "clearance": 15,
  "attendance_clearance": 15,
  "leave_clearance": 15,
  "shift_clearance": 15,
  "timesheet_clearance": 15,
  "payroll_clearance": 15,
  "role_id": 101,
  "department_id": 10,
  "branch_id": 1,
  "unread_notification_count": 3,
  "leave_balances": [
    {
      "leave_type": "CasualLeave",
      "balance": 10.0
    },
    {
      "leave_type": "SickLeave",
      "balance": 8.5
    },
    {
      "leave_type": "EarnedLeave",
      "balance": 2.0
    }
  ],
  "permissions": [
    "profile:READ",
    "profile:UPDATE",
    "attendance:CREATE",
    "attendance:READ",
    "monitor:READ",
    "leave:CREATE",
    "leave:READ",
    "leave-approvals:READ",
    "leave-approvals:APPROVE"
  ],
  "navigation_tree": [
    {
      "id": 1,
      "name": "People Hub",
      "slug": "people",
      "icon": "FolderIcon",
      "display_order": 1,
      "components": [
        {
          "id": 11,
          "parent_component_id": null,
          "name": "My Profile",
          "slug": "profile",
          "frontend_url": "/dashboard/profile",
          "component_path": "core-hr/ProfileView",
          "display_order": 1,
          "actions": ["READ", "UPDATE"]
        }
      ]
    },
    {
      "id": 2,
      "name": "Time & Attendance",
      "slug": "time",
      "icon": "ClockIcon",
      "display_order": 2,
      "components": [
        {
          "id": 21,
          "parent_component_id": null,
          "name": "My Attendance",
          "slug": "attendance",
          "frontend_url": "/dashboard/time/attendance",
          "component_path": "attendance/TimeView",
          "display_order": 1,
          "actions": ["CREATE", "READ"]
        }
      ]
    }
  ]
}
```

### 3.2 Step 2: Client Runtime Layout Construction Framework
Upon receipt of the initial permission data manifest, the browser runtime populates the application's global access memory store (e.g., using state libraries like Zustand or Redux).

1. **Auto-Generated Sidebar Assembly:**
   The layout rendering engine handles rendering tasks using an iterative tracking mechanism. The master application container checks `navigation_tree`, looping through module items to draw primary layout compartments utilizing the module `name` and the configured design code references in the `icon` entity field. Within each box, a nested mapper prints secondary components from the `components` list utilizing their `name` and `frontend_url` attributes.
2. **Dynamic Lazy-Route Injection:**
   The client router maps active component blocks strictly out of the payload fields. Frontends combine code chunks via a component mapper matching the incoming `component_path` string (e.g. using `COMPONENT_MAP[component.component_path]` defined in `src/modules/registry.tsx`). If an identity enters a route address string missing from the authorization list, the execution engine forces a fallback intercept to a non-permissive status layout screen.
3. **Contextual Action View Hiding:**
   Within page frames, granular function switches verify access via the corresponding element's `actions` list (e.g. `component.actions.includes("CREATE")`) or using the `permissions` state (e.g., checking if `"leave-approvals:APPROVE"` is in `session.permissions`):
   ```tsx
   // Automated interface action visibility tracking logic block
   const hasApprove = component.actions.includes("APPROVE");
   return (
     <div className="action-bar-container">
       {hasApprove && <ActionButton onClick={approveRequest}>Approve Leave</ActionButton>}
     </div>
   );
   ```

### 3.3 Step 3: Server-Side Enforcement Layer
Client UI components manipulate configuration attributes for representation and display filtering layout strategies only. Whenever a modification pipeline action invokes a backend API controller network endpoint request, security filters retrieve the calling authentication signature context, calculate the permission vector matrix mapping values relative to the database, and fail the network call if the requested CRUD process lacks the proper corresponding resource link permissions.

---

## 4. Frontend UI Components, CRUD Management, and CQRS Pattern Mapping

To enforce clean data boundaries, audit trace consistency, and security limits, the system implements a strict Command Query Responsibility Segregation (CQRS) architecture at the native IPC gate layer.

* **Queries (Read Operations):** Retrieve current database state without mutating values or appending logs. These correspond to `READ` actions and do not alter the cryptographic audit ledger.
* **Commands (Write/Mutation Operations):** Execute state changes (create, update, delete, sign, process, approve). Commands are gated by bitmask permissions, and all successful mutations write cryptographically chained entries to the append-only audit ledger (`storage.rs`).

Below is the definitive mapping of all frontend UI components defined in the application registry (including both active modules and futuristic/spec modules) to their targeted database entities, CRUD actions, and Rust backend IPC endpoints:

| UI Component (Path) | Module (ID) | Targeted Database Entities | CRUD Action | CQRS Queries (Read Backend APIs) | CQRS Commands (Write/Mutating Backend APIs) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **ProfileView**<br>(`core-hr/ProfileView`) | People Hub<br>(`core-hr`) | `employees`, `branches`, `departments` | READ, UPDATE | • `get_my_profile`<br>• `get_people_overview`<br>• `current_session` | • `apply_profile_self_service_update`<br>• `set_employee_password`<br>• `send_test_email`<br>• `login_local`<br>• `logout` |
| **TimeView**<br>(`attendance/TimeView`) | My Attendance<br>(`attendance`) | `attendance_logs`, `punch_queue` | CREATE, READ | • `get_attendance_state` | • `punch`<br>• `sync_punch_queue` |
| **HRLiveMonitor**<br>(`attendance/HRLiveMonitor`) | Live Monitor<br>(`hr-live-monitor`) | `attendance_logs`, `employees` | READ, UPDATE | • `get_attendance_monitor` | • `verify_ledger_integrity` |
| **LeaveView**<br>(`leave/LeaveView`) | Leave<br>(`leave`) | `leave_balances`, `leave_requests` | CREATE, READ | • `get_leave_balances`<br>• `get_leave_requests` | • `submit_leave_request` |
| **HRLeaveApprovals**<br>(`leave/HRLeaveApprovals`) | Leave Approvals<br>(`leave-approvals`) | `leave_requests`, `employees` | READ, APPROVE | • `get_team_absences` | • `approve_leave_request`<br>• `reject_leave_request` |
| **RosterView**<br>(`shifts/RosterView`) | Shifts<br>(`shifts`) | `shift_templates`, `rota_assignments` | CREATE, READ, UPDATE | • `get_shift_templates`<br>• `get_rota_assignments` | • `define_shift_template`<br>• `commit_rota_assignment` |
| **TimesheetsView**<br>(`timesheets/TimesheetsView`) | Timesheets<br>(`timesheets`) | `timesheet_entries`, `projects` | CREATE, READ, UPDATE | • `get_projects`<br>• `get_timesheet_entries`<br>• `get_billing_report` | • `submit_timesheet_entry`<br>• `submit_week`<br>• `approve_week` |
| **RbacView**<br>(`rbac/RbacView`) | RBAC Security<br>(`rbac`) | `roles`, `role_permissions`, `employees` | CREATE, READ, UPDATE, DELETE | • `list_roles`<br>• `get_employees_with_roles` | • `create_role`<br>• `update_role`<br>• `delete_role`<br>• `assign_role`<br>• `unassign_role` |
| **PayrollView**<br>(`payroll/PayrollView`) | Payroll<br>(`payroll`) | `payroll_periods`, `payroll_entries`, `salary_structures` | CREATE, READ, UPDATE | • `get_payroll_periods`<br>• `compute_payroll_readiness`<br>• `get_payroll_entries`<br>• `get_payslip_release_status`<br>• `get_my_payslip`<br>• `get_payslip_download_url`<br>• `get_tax_declaration`<br>• `get_salary_structures`<br>• `get_employee_salaries`<br>• `get_notifications`<br>• `get_unread_notification_count` | • `create_payroll_period`<br>• `process_payroll_run`<br>• `apply_manual_adjustment`<br>• `mark_entry_reviewed`<br>• `approve_payroll_run`<br>• `schedule_payslip_release`<br>• `submit_tax_declaration`<br>• `upsert_salary_structure`<br>• `execute_pending_releases`<br>• `mark_notification_read`<br>• `mark_all_notifications_read` |
| **RecruitmentView**<br>(`recruitment/RecruitmentView`) | Recruitment<br>(`recruitment`) | `candidates`, `employees` | CREATE, READ, UPDATE, DELETE | • `get_candidates` | • `create_candidate`<br>• `update_candidate`<br>• `delete_candidate`<br>• `convert_candidate_to_employee` |
| **OnboardingView**<br>(`onboarding/OnboardingView`) | Onboarding<br>(`onboarding`) | `onboarding_tasks` | CREATE, READ, UPDATE, DELETE | • `get_onboarding_tasks` | • `create_onboarding_task`<br>• `update_onboarding_task`<br>• `delete_onboarding_task`<br>• `finalize_onboarding_task` |
| **InternsView**<br>(`interns/InternsView`) | Interns<br>(`interns`) | `interns`, `employees` | CREATE, READ, UPDATE, DELETE | • `get_interns` | • `create_intern`<br>• `update_intern`<br>• `delete_intern`<br>• `convert_intern_to_employee` |
| **ExitOffboardingView**<br>(`exit-offboarding/ExitOffboardingView`) | Exits<br>(`exit-offboarding`) | `exit_requests`, `exit_clearances` | CREATE, READ, UPDATE, DELETE | • `get_exit_requests`<br>• `get_exit_clearances` | • `initiate_exit`<br>• `update_exit_request`<br>• `delete_exit_request`<br>• `update_clearance_status` |
| **DocumentsView**<br>(`documents/DocumentsView`) | Documents<br>(`documents`) | `secure_documents` | CREATE, READ, UPDATE, DELETE | • `get_secure_documents` | • `create_secure_document`<br>• `update_secure_document`<br>• `delete_secure_document`<br>• `apply_cryptographic_signature` |
| **AiMonitoringView**<br>(`ai-monitoring/AiMonitoringView`) | AI Monitoring<br>(`ai-monitoring`) | `ai_telemetry_logs`, `credits` | CREATE, READ | • `get_local_quota_state`<br>• `get_local_telemetry_history`<br>• `get_local_enterprise_logs`<br>• `get_local_enterprise_summary` | • `log_cli_invocation_local`<br>• `update_local_hud_settings`<br>• `allocate_local_credits`<br>• `reset_local_timers`<br>• `verify_session_integrity`<br>• `log_cli_invocation` |
| **AutomationView**<br>(`automation/AutomationView`) | Automation<br>(`workflow-automation`) | `workflow_rules`, `webhook_logs` | CREATE, READ, UPDATE, DELETE | *(Inherits automation queries)* | *(Inherits automation rules triggers)* |
| **OnlineSyncView**<br>(`online-sync/OnlineSyncView`) | Online Sync<br>(`online-sync`) | `sync_buffers`, `sync_status` | READ, EXECUTE | *(Inherits sync status queries)* | *(Inherits sync trigger commands)* |
| **SalaryRevisionPlanner**<br>(`compensation/SalaryRevisionPlanner`) | Compensation<br>(`compensation`) | `salary_revisions`, `employee_salaries` | CREATE, READ, UPDATE | • `get_salary_revisions`<br>• `get_salary_structures` | • `propose_salary_revision`<br>• `execute_revision_releases` |
| **HikeSanctionGate**<br>(`compensation/HikeSanctionGate`) | Compensation<br>(`compensation`) | `hike_gates`, `salary_revisions` | READ, APPROVE | • `get_pending_sanctions` | • `sanction_performance_hike` |
| **TravelTripConsole**<br>(`expense/TravelTripConsole`) | Expenses<br>(`expense`) | `travel_trips`, `expense_claims` | CREATE, READ, UPDATE | • `get_travel_trips`<br>• `get_expense_claims` | • `submit_trip_request`<br>• `submit_expense_claim` |
| **ReceiptVerificationVault**<br>(`expense/ReceiptVerificationVault`) | Expenses<br>(`expense`) | `expense_claims` | READ, APPROVE | • `verify_receipt_hash` | • `process_reimbursement` |
| **NineBoxMatrixPlot**<br>(`performance/NineBoxMatrixPlot`) | Performance<br>(`performance`) | `performance_cycles`, `kra_records` | CREATE, READ, UPDATE | • `get_performance_snapshots`<br>• `get_kra_records` | • `submit_kra_grades`<br>• `finalize_appraisal_rating` |
| **Anonymous360Feedback**<br>(`performance/Anonymous360Feedback`) | Performance<br>(`performance`) | `peer_feedback` | CREATE, READ | • `get_anonymous_feedback_cohort` | • `submit_peer_feedback` |
| **OKRTreeExplorer**<br>(`okr/OKRTreeExplorer`) | OKRs<br>(`okr`) | `okr_objectives`, `okr_key_results` | CREATE, READ, UPDATE | • `get_okr_objective_tree`<br>• `get_key_result_details` | • `create_okr_objective`<br>• `update_okr_key_result` |
| **KRCheckinCascade**<br>(`okr/KRCheckinCascade`) | OKRs<br>(`okr`) | `okr_checkins`, `okr_key_results` | CREATE, READ | • `get_recent_kr_checkins` | • `register_kr_checkin` |
| **CurriculumMatrix**<br>(`lms/CurriculumMatrix`) | Learning<br>(`lms`) | `courses`, `course_enrollments` | CREATE, READ | • `get_course_catalog`<br>• `get_course_enrollments` | • `enroll_in_course`<br>• `update_course_progress` |
| **AssessmentTicker**<br>(`lms/AssessmentTicker`) | Learning<br>(`lms`) | `course_lessons` | READ, EXECUTE | • `verify_lesson_accessibility` | • `complete_lesson`<br>• `submit_assessment` |
| **PulseSurveyConsole**<br>(`engagement/PulseSurveyConsole`) | Engagement<br>(`engagement`) | `surveys`, `survey_responses` | CREATE, READ | • `get_active_surveys` | • `submit_survey_response` |
| **PeerRecognitionFeed**<br>(`engagement/PeerRecognitionFeed`) | Engagement<br>(`engagement`) | `peer_recognitions` | CREATE, READ | • `get_recognition_feed` | • `publish_peer_recognition` |
| **ConfidentialGrievanceTerminal**<br>(`helpdesk/ConfidentialGrievanceTerminal`) | Helpdesk<br>(`helpdesk`) | `helpdesk_tickets`, `helpdesk_threads` | CREATE, READ, UPDATE | • `get_my_helpdesk_tickets`<br>• `get_ticket_thread` | • `submit_helpdesk_ticket`<br>• `send_secure_thread_message` |
| **IncidentSlaDashboard**<br>(`helpdesk/IncidentSlaDashboard`) | Helpdesk<br>(`helpdesk`) | `helpdesk_tickets` | READ, UPDATE | • `get_all_incident_tickets` | • `update_ticket_status`<br>• `assign_ticket_to_owner` |
| **SanitizedMessagingMatrix**<br>(`collaboration/SanitizedMessagingMatrix`) | Collaboration<br>(`collaboration`) | `channels`, `channel_messages` | CREATE, READ | • `get_collaboration_channels`<br>• `get_channel_messages` | • `dispatch_channel_message`<br>• `create_channel` |
| **BroadcastReadMonitor**<br>(`collaboration/BroadcastReadMonitor`) | Collaboration<br>(`collaboration`) | `broadcasts`, `broadcast_reads` | CREATE, READ | • `get_active_broadcasts`<br>• `get_broadcast_read_stats` | • `publish_broadcast`<br>• `mark_broadcast_as_read` |
| **MetricVarianceRadar**<br>(`analytics/MetricVarianceRadar`) | Analytics<br>(`analytics`) | `metric_snapshots` | READ | • `get_metric_snapshots_key_period`<br>• `get_local_enterprise_summary` | • `generate_variance_alert_trigger` |


