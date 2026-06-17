export interface AdjustmentDto {
  id: string;
  field_name: string;
  old_value: number;
  new_value: number;
  justification: string;
  adjusted_by_name: string;
  created_at: string;
}
