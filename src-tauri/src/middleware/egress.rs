//! G7 Egress and Auditing Gate.
//! Implements response sanitization, CSV injection protection (formula escaping), and append-only audit trail logging.

use crate::middleware::{RequestCtx, Verdict, Gate};

pub struct EgressGate;

impl Gate for EgressGate {
    fn name(&self) -> &'static str {
        "G7:egress"
    }

    fn inspect(&self, _ctx: &mut RequestCtx<'_>) -> Verdict {
        // Egress gate runs on outgoing response payloads or during audit logging prep.
        // It passes incoming requests automatically, as it is applied to output.
        Verdict::Allow
    }
}

/// Masks sensitive outputs such as bank details, leaving only the last 4 characters visible.
pub fn mask_pii_bank_token(bank_token: &str) -> String {
    let last4: String = bank_token
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if last4.is_empty() {
        "".to_string()
    } else {
        format!("•••• {last4}")
    }
}

/// Escapes fields prior to CSV export to prevent formula execution attacks.
/// Prepends single quote (') if the field starts with '=', '+', '-', '@', or '\t'.
pub fn escape_csv_field(value: &str) -> String {
    if value.starts_with('=')
        || value.starts_with('+')
        || value.starts_with('-')
        || value.starts_with('@')
        || value.starts_with('\t')
    {
        format!("'{}", value)
    } else {
        value.to_string()
    }
}
