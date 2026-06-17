export interface SchedulePayslipRelease {
  period_id: string;
  employee_ids?: string[] | null;
  scheduled_at?: string | null;
}
