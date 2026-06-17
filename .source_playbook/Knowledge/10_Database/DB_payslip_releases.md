# Database Table — payslip_releases

Scheduler releases for employee payslip releases and notifications.

## Schema Columns
- `id (INTEGER PK)`
- `period_id (INTEGER REFERENCES payroll_periods)`
- `employee_id (INTEGER REFERENCES employees)`
- `released_by (INTEGER REFERENCES employees)`
- `released_at (TEXT)`
- `scheduled_at (TEXT)`
- `status (TEXT)`

## Relations (Graph Links)
- [[DB_payroll_periods]]
- [[DB_employees]]
