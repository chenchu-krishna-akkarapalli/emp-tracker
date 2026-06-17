# Role-Based Access Control (RBAC) Architecture Blueprint for HRMS

This document establishes a standardized, generic architecture blueprint for a Role-Based Access Control (RBAC) framework within a Human Resources Management System (HRMS). It is intentionally designed to scale across both **IT Firms** (characterized by distributed tech hubs, remote workers, and agile project structures) and **Non-IT Firms** (characterized by physical production plants, retail locations, multi-shift operations, and supply chain logistics).

---

## 1. Corrected Architectural Statement

To eliminate semantic ambiguity, the foundational structural definition of the enterprise HRMS hierarchy is defined as follows:

> **"In a generic Role-Based Access Control (RBAC) architecture for an HRMS, the Organization is structurally segmented into physical or geographical Branches (Locations). Within each Branch, the system defines functional Departments. Individual Employees are mapped to a specific Department within a designated Branch and are assigned standardized Roles. Access permissions to HRMS modules, workflows, and sensitive data entities are strictly bound to these Roles rather than being mapped directly to individual employees."**

---

## 2. Enterprise Structural Hierarchy

Enterprise infrastructure models the organization as a strict hierarchy to manage data scopes, visibility constraints, and reporting lines. 

```
[Organization Root]
       └── [Branch / Location]
                  └── [Department]
                             └── [Role]
                                    └── [Employee / Identity]
```

### 2.1 Component Breakdown
1. **Organization (Root Entity):** Represents the entire legal enterprise entity. Global corporate policies, master data schemas, and high-level compliance configurations are defined at this level.
2. **Branches / Locations (Physical/Geographical Boundary):** Splits the organization by physical or legal operating entities (e.g., Tech Hubs, Corporate Offices, Fulfillment Centers, Factories). This controls localization factors such as regional labor laws, holiday calendars, timezone defaults, and tax jurisdictions.
3. **Departments (Functional Units):** Divisions based on business operations. The **HR Department** is structurally equivalent to any other business unit (like Engineering or Logistics) but is assigned specific security roles that allow cross-departmental data access.
4. **Roles (The Permissions Anchor):** A logical collection of access rights, operations, and field-level permissions. Roles decouple individual employee identities from system capabilities.
5. **Employees (Identities):** The end-users or service accounts that inherit permissions exclusively by mapping to a designated Role within their contextual Branch and Department.

---

## 3. Comparative Architecture Matrix (IT vs. Non-IT)

To maintain strict generalizability, the following matrix demonstrates how identical structural entities translate to concrete operational concepts across diverse industry sectors without altering the underlying database or authorization schema.

| Architectural Entity | IT Firm Implementation | Non-IT Firm Implementation (Manufacturing/Retail) |
| :--- | :--- | :--- |
| **Branch / Location** | • San Francisco Tech HQ<br>• Bengaluru Development Center<br>• Remote Worker Hub (Virtual Branch) | • Chicago Assembly Plant No. 4<br>• Munich Distribution Center<br>• London Flagship Retail Store |
| **Department** | • Product Engineering<br>• Cloud Infrastructure Security<br>• Talent Acquisition (HR Sub-unit) | • Quality Assurance & Testing<br>• Assembly Line Procurement<br>• Employee Relations (HR Sub-unit) |
| **Role** | • `Principal_Software_Engineer`<br>• `DevOps_Lead`<br>• `HR_Compensation_Analyst` | • `Plant_Operations_Manager`<br>• `Shift_Floor_Supervisor`<br>• `HR_Benefits_Specialist` |
| **Employee Identity** | • John Doe (ID: IT-4011)<br>• Inherits `DevOps_Lead` in SF Branch | • Jane Smith (ID: NIT-8892)<br>• Inherits `Shift_Floor_Supervisor` in Chicago |

---

## 4. Role-Based Access Control Data Model

The logical relational model enforces relational integrity between users, roles, permissions, and organizational contexts.

```
+---------------+        1:N        +-------------------+
|  Organization | ----------------> |  Branch/Location  |
+---------------+                   +-------------------+
                                              |
                                              | 1:N
                                              v
+---------------+        1:N        +-------------------+
|     Role      | <---------------- |    Department     |
+---------------+                   +-------------------+
        |                                     |
        | 1:N (via Mapping)                   | 1:N
        v                                     v
+-------------------------------------------------------+
|                       Employee                        |
+-------------------------------------------------------+
```

### 4.1 Definitive Relational Rules
* **Branch-to-Department:** A Department exists within the context of a Branch. In global deployments, the "Engineering" department in the *London Branch* may have distinct budget codes and reporting managers compared to the "Engineering" department in the *Tokyo Branch*.
* **Employee Assignment:** An Employee is provisioned into a specific Branch and Department combo.
* **Role Association:** An Employee is granted a designated Role. A Role contains granular application-level permissions (e.g., dynamic component-level actions).
* **Identifier Representation:** All entities in this database model employ `BIGSERIAL` for primary keys (auto-incrementing integers) and `BIGINT` for all foreign key references to ensure database indexing efficiency and clean type parity between the native and backend ecosystem layers.

---

## 5. Architectural Integrity and Security Rules

To ensure real-world viability and pass strict enterprise IT audits (such as SOC2, ISO 27001, or SOX compliance), the HRMS architecture enforces three programmatic rules:

### Rule 5.1: The HR Global Data Access Pattern
While the Human Resources department is structurally structured as a peer department to operational units, the Roles nested within HR (`HR_Admin`, `Payroll_Specialist`) are granted **Cross-Contextual Data Access Flags**. This allows an individual holding an HR role in the *Corporate Branch* to read and write employee profile objects across all other operational branches and departments, subject to localization scoping filters.

### Rule 5.2: Hierarchy and Permission Inheritance
Permissions flow deterministically down functional role ladders. For example, a `Department_Head` role automatically inherits the full permission set of a `Line_Manager` role within that same departmental branch, preventing redundant privilege management.

### Rule 5.3: Strict Separation of Duties (SoD)
The authorization engine enforces mutually exclusive role checks at the runtime layer. An identity assigned a role capable of initiating a critical transactional workflow (e.g., `Submit_Expense_Claim` or `Initiate_Salary_Adjustment`) is programmatically barred from executing an approval role (e.g., `Finance_Approver`) on that same transactional object instance, regardless of their organizational seniority.
