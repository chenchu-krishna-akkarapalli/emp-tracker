export interface PayslipReleaseStatusDto {
  employee_id: string;
  full_name: string;
  employee_code: string;
  status: "pending" | "scheduled" | "released";
  released_at?: string | null;
  scheduled_at?: string | null;
}
