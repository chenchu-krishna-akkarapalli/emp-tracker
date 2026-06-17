export interface NotificationDto {
  id: string;
  kind:
    | "payslip_released"
    | "payroll_approved"
    | "tax_reminder"
    | "system"
    | "leave_applied"
    | "leave_approved"
    | "leave_rejected";
  title: string;
  body: string;
  // Hub (web/android) serializes this as a JSON object; desktop SQLite returns a
  // JSON string. Consumers normalize via parsePayload() in NotificationBell.
  payload_json?: string | Record<string, unknown> | null;
  read_at?: string | null;
  created_at: string;
}
