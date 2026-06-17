# RBAC Tree Architecture Design Specification

This document presents the relational database schema, entities, fields, constraints, and relationships required to integrate the hierarchical access control flow from `infra_v1.md` into the `employee-tracker` platform.

---

## 1. Enterprise Tree Hierarchy (Overview)

The organization is modeled as a strict hierarchical tree. This structure ensures clean data scoping, localization of security parameters, and deterministic permission inheritance.

```
[Organization]
      └── [Branch / Location]
                 └── [Department] (Supports multi-level nesting)
                            └── [Role] (Platform vs. Departmental)
                                   └── [Employee / User]
```

To support both **Platform Roles** (global systems, IT management, cross-tenant administration) and **Departmental Roles** (functional roles scoped strictly within a specific department/branch), we decouple the role scope using a nullable department reference and a type constraint check.

---

## 2. Entity Relationship Diagram (ERD)

```mermaid
erDiagram
    ORGANIZATION ||--o{ BRANCH : contains
    BRANCH ||--o{ DEPARTMENT : contains
    DEPARTMENT ||--o{ DEPARTMENT : "sub-departments (parent_id)"
    DEPARTMENT ||--o{ ROLE : scopes
    ROLE ||--o{ ROLE : "inherits (parent_role_id)"
    ROLE ||--o{ EMPLOYEE : defines
    BRANCH ||--o{ EMPLOYEE : located_at
    DEPARTMENT ||--o{ EMPLOYEE : works_in
    EMPLOYEE ||--o{ DEPARTMENT : heads
```

---

## 3. Database Schema Definitions (PostgreSQL Dialect)

All tables use `BIGSERIAL` for primary keys and `BIGINT` for foreign keys to ensure indexing performance and strict compatibility with standard Rust and TypeScript integer types.

### 3.1 Organizations Table
```sql
CREATE TABLE organizations (
    id BIGSERIAL PRIMARY KEY,
    name VARCHAR(255) NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP
);
```

### 3.2 Branches Table
Controls localized settings (holidays, timezones, legal constraints).
```sql
CREATE TABLE branches (
    id BIGSERIAL PRIMARY KEY,
    organization_id BIGINT NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,
    timezone VARCHAR(50) NOT NULL DEFAULT 'UTC',
    location_data JSONB, -- Stores metadata like region code, postal code, tax ID
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX idx_branches_org ON branches(organization_id);
```

### 3.3 Departments Table
Supports multi-level sub-departments using a self-referencing `parent_id`.
```sql
CREATE TABLE departments (
    id BIGSERIAL PRIMARY KEY,
    branch_id BIGINT NOT NULL REFERENCES branches(id) ON DELETE CASCADE,
    parent_id BIGINT REFERENCES departments(id) ON DELETE SET NULL, -- Self-reference for sub-departments
    name VARCHAR(255) NOT NULL,
    department_head_id BIGINT, -- Linked to employee ID (foreign key added below)
    budget_limit NUMERIC(14,2) NOT NULL DEFAULT 0.00,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX idx_departments_branch ON departments(branch_id);
CREATE INDEX idx_departments_parent ON departments(parent_id);
```

### 3.4 Roles Table
Enforces distinction between platform-wide and department-specific roles through a check constraint.
```sql
CREATE TABLE roles (
    id BIGSERIAL PRIMARY KEY,
    name VARCHAR(255) NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    
    -- Scope partitioning constraint
    scope VARCHAR(50) NOT NULL CHECK (scope IN ('platform', 'departmental')),
    
    -- NULL if scope = 'platform'; MUST be populated if scope = 'departmental'
    department_id BIGINT REFERENCES departments(id) ON DELETE CASCADE,
    
    -- Parent role reference for permission inheritance
    parent_role_id BIGINT REFERENCES roles(id) ON DELETE SET NULL,
    
    is_system BOOLEAN NOT NULL DEFAULT FALSE, -- Protects critical roles (Super Admin, IT) from deletion
    rank_level INT NOT NULL DEFAULT 1,       -- Lower ranks report to higher ranks
    
    -- Permissions Bitmasks
    clearance_mask BIGINT NOT NULL DEFAULT 0,
    attendance_mask BIGINT NOT NULL DEFAULT 0,
    leave_clearance_mask BIGINT NOT NULL DEFAULT 0,
    shift_clearance_mask BIGINT NOT NULL DEFAULT 0,
    timesheet_clearance_mask BIGINT NOT NULL DEFAULT 0,
    payroll_clearance_mask BIGINT NOT NULL DEFAULT 0,
    
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP,
    
    -- Check to ensure Departmental roles have department_id set, and Platform roles do not
    CONSTRAINT chk_role_scope_department CHECK (
        (scope = 'platform' AND department_id IS NULL) OR
        (scope = 'departmental' AND department_id IS NOT NULL)
    )
);
CREATE UNIQUE INDEX idx_roles_name ON roles(name);
CREATE INDEX idx_roles_dept ON roles(department_id);
```

### 3.5 Employees Table
```sql
CREATE TABLE employees (
    id BIGSERIAL PRIMARY KEY,
    employee_code VARCHAR(50) UNIQUE NOT NULL,
    full_name VARCHAR(120) NOT NULL,
    email VARCHAR(255) UNIQUE NOT NULL,
    password_hash VARCHAR(255) NOT NULL,
    
    -- Scoping relationships
    branch_id BIGINT REFERENCES branches(id) ON DELETE SET NULL,
    department_id BIGINT REFERENCES departments(id) ON DELETE SET NULL,
    role_id BIGINT NOT NULL REFERENCES roles(id),
    
    status VARCHAR(50) NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'terminated', 'suspended')),
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP,
    
    -- Integrity Check: Employee department and role department must match if the role is departmental
    CONSTRAINT chk_employee_department_match CHECK (
        department_id IS NOT NULL OR role_id IN (SELECT id FROM roles WHERE scope = 'platform')
    )
);
CREATE INDEX idx_employees_role ON employees(role_id);
CREATE INDEX idx_employees_dept ON employees(department_id);

-- Add head constraint to departments after employees table is initialized
ALTER TABLE departments ADD CONSTRAINT fk_departments_head FOREIGN KEY (department_head_id) REFERENCES employees(id) ON DELETE SET NULL;
```

---

## 4. Role Hierarchy Mapping

### 4.1 Platform Roles (Cross-Contextual Access)
These roles are **not** bound to any branch or department (`department_id IS NULL`). The authorization engine evaluates their scope as global.

| Role Name | Scope | Description | Primary Clearances |
| :--- | :--- | :--- | :--- |
| **Super Admin** | `platform` | Full root access across the system; overrides all constraints. | Full bitmasks on all modules |
| **IT Admin** | `platform` | Manage system settings, audit logging, integrations, hardware clocks. | IT config & logging permissions |
| **Admin** | `platform` | Standard platform-wide administration (e.g., global reporting). | Read-all & manage-all (non-destructive) |

### 4.2 Departmental Roles (Context-Scoped Access)
These roles are strictly bound to functional departments (`department_id IS NOT NULL`). They operate solely within their branch and department boundaries unless granted explicit cross-contextual flags.

* **Engineering Department**: `Software_Engineer`, `DevOps_Lead`, `Engineering_Director`
* **HR Department**: `HR_Recruiter`, `Payroll_Specialist`, `HR_Director`
* **Operations Department**: `Floor_Supervisor`, `Assembly_Technician`

---

## 5. Security and Relational Scoping Rules

1. **Platform Access Rule**: If an employee has a `platform` scope role, they are not constrained by branch or department filters. For example, a `Super Admin` can access and modify records in any branch.
2. **Departmental Isolation Rule**: If an employee is assigned a `departmental` scope role, their data visibility and action execution are constrained to their assigned `branch_id` and `department_id` (and any nested sub-departments).
3. **Cross-Departmental Delegation (e.g., HR Roles)**: Roles in the HR department are functionally departmental, but their permissions include a `CROSS_BRANCH_ACCESS` flag. The authorization engine reads this flag to grant HR personnel access to employee profiles outside their corporate location.
4. **Mutually Exclusive Role Enforcement (SoD)**: Submitting an action (e.g., initiating a payroll run) and approving that same action must require distinct roles, preventing vertical privilege escalation.

---

## Implementation Status (2026-06-14)

The org→branch→department→role→employee bigint hierarchy was already deployed (see
`updated_rbac_architecture.md`). This spec's **delta — role scope partitioning — is now
applied** (`deploy/postgres/init/15_rbac_role_scope.sql`, idempotent, applied live):

- `roles.scope VARCHAR(50)` (`platform` | `departmental`) + `roles.parent_role_id`
  (self-FK for permission inheritance) added.
- Existing roles classified by department binding: `HR Administrator`/`Project Manager`/
  `Team Lead` → `departmental`; **platform taxonomy seeded** — `Super Admin` (rank 100,
  full masks), `IT Admin` (rank 90), `Admin` (rank 80), all `is_system=true`,
  `department_id NULL`.
- Integrity constraints attached and verified live: `chk_role_scope` (enum) and
  `chk_role_scope_department` (platform ⇒ NULL dept, departmental ⇒ NOT NULL dept) — a
  test `INSERT` of `(scope='platform', department_id=10)` was correctly rejected.

**Deferred (next layer):** the §5 authorization *runtime* rules — platform roles bypassing
branch/department scope filters, departmental isolation on every scoped query, the HR
`CROSS_BRANCH_ACCESS` flag, and SoD enforcement — are not yet wired into the AEGIS gates;
the schema foundation above is what they will build on. NOTE: the ERD's
`chk_employee_department_match` CHECK uses a subquery, which PostgreSQL does not allow in
CHECK constraints — it must be enforced by a trigger or in the application layer instead.
