export interface PayrollReadinessItemDto {
  employee_id: string;
  employee_code: string;
  full_name: string;
  score: number;
  flags: string[];
  is_auto_eligible: boolean;
}
