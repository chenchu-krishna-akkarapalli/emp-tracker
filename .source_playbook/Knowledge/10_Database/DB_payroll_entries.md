# Database Table — payroll_entries

Master payroll slips generated for employees containing gross-to-net pay details.

## Schema Columns
- `id (INTEGER PK)`
- `period_id (INTEGER REFERENCES payroll_periods)`
- `employee_id (INTEGER REFERENCES employees)`
- `gross_salary (REAL)`
- `basic_pay (REAL)`
- `hra (REAL)`
- `special_allowance (REAL)`
- `lop_days (REAL)`
- `lop_deduction (REAL)`
- `pf_employee (REAL)`
- `esi_employee (REAL)`
- `pt (REAL)`
- `tds (REAL)`
- `net_salary (REAL)`
- `prev_net_salary (REAL)`
- `variance_pct (REAL)`
- `anomaly_flags (TEXT)`
- `readiness_score (INTEGER)`
- `status (TEXT)`
- `created_at (TEXT)`
- `updated_at (TEXT)`

## Relations (Graph Links)
- [[DB_payroll_periods]]
- [[DB_employees]]
