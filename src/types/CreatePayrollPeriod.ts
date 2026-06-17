export interface CreatePayrollPeriod {
  period_label: string;
  start_date: string;
  end_date: string;
  process_mode: "auto" | "manual" | "hybrid";
  auto_release_at?: string | null;
}
