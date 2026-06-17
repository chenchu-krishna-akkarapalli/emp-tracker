//! Mailer — SMTP payslip email delivery via lettre (STARTTLS / Gmail).
//! Called from the payroll release handler; all sends are async non-blocking.

use lettre::{
    message::{header::ContentType, Mailbox, MultiPart, SinglePart},
    transport::smtp::authentication::Credentials,
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
};

#[derive(Clone, Debug)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub from_name: String,
}

impl SmtpConfig {
    pub fn from_env() -> Result<Self, String> {
        Ok(SmtpConfig {
            host: std::env::var("SMTP_HOST")
                .unwrap_or_else(|_| "smtp.gmail.com".to_string()),
            port: std::env::var("SMTP_PORT")
                .unwrap_or_else(|_| "587".to_string())
                .parse::<u16>()
                .map_err(|_| "SMTP_PORT must be a valid port number".to_string())?,
            username: std::env::var("SMTP_USERNAME")
                .map_err(|_| "SMTP_USERNAME must be set".to_string())?,
            password: std::env::var("SMTP_PASSWORD")
                .map_err(|_| "SMTP_PASSWORD must be set".to_string())?,
            from_name: std::env::var("SMTP_FROM_NAME")
                .unwrap_or_else(|_| "Employee Tracker HRMS".to_string()),
        })
    }
}

/// All the data needed to render a payslip email.
#[derive(Debug, Clone)]
pub struct PayslipEmailData {
    pub period_label: String,
    pub employee_code: String,
    pub full_name: String,
    pub gross_salary: f64,
    pub basic_pay: f64,
    pub hra: f64,
    pub special_allowance: f64,
    pub lop_days: f64,
    pub lop_deduction: f64,
    pub pf_employee: f64,
    pub esi_employee: f64,
    pub pt: f64,
    pub tds: f64,
    pub net_salary: f64,
}

fn fmt_inr(v: f64) -> String {
    format!("₹{:.2}", v)
}

fn render_payslip_html(data: &PayslipEmailData, download_url: &str) -> String {
    let total_deductions =
        data.lop_deduction + data.pf_employee + data.esi_employee + data.pt + data.tds;
    let efficiency = if data.gross_salary > 0.0 {
        ((data.net_salary / data.gross_salary) * 100.0).round() as u32
    } else {
        0
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8"/>
<meta name="viewport" content="width=device-width,initial-scale=1"/>
<title>Payslip – {period}</title>
</head>
<body style="margin:0;padding:0;background:#0a0d14;font-family:'Segoe UI',system-ui,sans-serif;">
<table width="100%" cellpadding="0" cellspacing="0" style="background:#0a0d14;">
  <tr><td align="center" style="padding:32px 16px;">

    <!-- Card -->
    <table width="600" cellpadding="0" cellspacing="0"
           style="background:linear-gradient(135deg,#111827 0%,#0f1623 100%);
                  border:1px solid rgba(255,255,255,0.08);
                  border-radius:20px;overflow:hidden;max-width:600px;">

      <!-- Header -->
      <tr>
        <td style="background:linear-gradient(135deg,#00d4ff 0%,#7c3aed 100%);padding:28px 32px;">
          <table width="100%" cellpadding="0" cellspacing="0">
            <tr>
              <td>
                <div style="font-size:11px;font-weight:600;letter-spacing:3px;
                            color:rgba(255,255,255,0.7);text-transform:uppercase;margin-bottom:4px;">
                  Employee Tracker HRMS
                </div>
                <div style="font-size:22px;font-weight:700;color:#fff;">
                  Payslip — {period}
                </div>
              </td>
              <td align="right">
                <div style="background:rgba(255,255,255,0.15);border-radius:12px;
                            padding:8px 14px;display:inline-block;">
                  <div style="font-size:10px;color:rgba(255,255,255,0.7);
                              letter-spacing:2px;text-transform:uppercase;">Employee</div>
                  <div style="font-size:14px;font-weight:600;color:#fff;font-family:monospace;">
                    {emp_code}
                  </div>
                </div>
              </td>
            </tr>
          </table>
        </td>
      </tr>

      <!-- Employee Name -->
      <tr>
        <td style="padding:24px 32px 0;">
          <div style="font-size:18px;font-weight:600;color:#f1f5f9;">
            Dear {name},
          </div>
          <div style="font-size:13px;color:#64748b;margin-top:4px;">
            Your payslip for <strong style="color:#00d4ff;">{period}</strong> is ready.
            Please review the breakdown below.
          </div>
        </td>
      </tr>

      <!-- Breakdown -->
      <tr>
        <td style="padding:24px 32px;">
          <table width="100%" cellpadding="0" cellspacing="0">

            <!-- Earnings -->
            <tr>
              <td width="48%" valign="top">
                <div style="font-size:10px;font-weight:600;letter-spacing:2px;
                            color:#00d4ff;text-transform:uppercase;margin-bottom:12px;">
                  Earnings
                </div>
                {earning_rows}
                <table width="100%" cellpadding="6" cellspacing="0"
                       style="border-top:1px solid rgba(255,255,255,0.1);margin-top:8px;">
                  <tr>
                    <td style="font-size:12px;font-weight:600;color:#94a3b8;">Gross Salary</td>
                    <td align="right" style="font-size:13px;font-weight:700;color:#f1f5f9;">
                      {gross}
                    </td>
                  </tr>
                </table>
              </td>
              <td width="4%"></td>
              <!-- Deductions -->
              <td width="48%" valign="top">
                <div style="font-size:10px;font-weight:600;letter-spacing:2px;
                            color:#f87171;text-transform:uppercase;margin-bottom:12px;">
                  Deductions
                </div>
                {deduction_rows}
                <table width="100%" cellpadding="6" cellspacing="0"
                       style="border-top:1px solid rgba(255,255,255,0.1);margin-top:8px;">
                  <tr>
                    <td style="font-size:12px;font-weight:600;color:#94a3b8;">Total Deductions</td>
                    <td align="right" style="font-size:13px;font-weight:700;color:#f87171;">
                      -{total_ded}
                    </td>
                  </tr>
                </table>
              </td>
            </tr>

          </table>
        </td>
      </tr>

      <!-- Net Pay -->
      <tr>
        <td style="padding:0 32px 24px;">
          <table width="100%" cellpadding="0" cellspacing="0"
                 style="background:linear-gradient(135deg,rgba(0,212,255,0.08) 0%,rgba(124,58,237,0.08) 100%);
                        border:1px solid rgba(0,212,255,0.2);border-radius:14px;padding:20px 24px;">
            <tr>
              <td>
                <div style="font-size:11px;font-weight:600;letter-spacing:2px;
                            color:rgba(255,255,255,0.5);text-transform:uppercase;">Net Pay</div>
                <div style="font-size:32px;font-weight:800;color:#00d4ff;margin-top:4px;">
                  {net}
                </div>
                <div style="margin-top:10px;background:rgba(0,0,0,0.3);
                            border-radius:99px;height:6px;overflow:hidden;">
                  <div style="background:linear-gradient(90deg,#00d4ff,#7c3aed);
                              width:{eff}%;height:100%;border-radius:99px;"></div>
                </div>
                <div style="font-size:11px;color:#64748b;margin-top:6px;">
                  {eff}% pay efficiency after all deductions
                </div>
              </td>
            </tr>
          </table>
        </td>
      </tr>

      <!-- CTA -->
      <tr>
        <td align="center" style="padding:0 32px 32px;">
          <a href="{dl_url}"
             style="display:inline-block;background:linear-gradient(135deg,#00d4ff,#7c3aed);
                    color:#fff;text-decoration:none;font-weight:600;font-size:14px;
                    padding:14px 32px;border-radius:12px;letter-spacing:0.5px;">
            📥 Download Full Payslip
          </a>
        </td>
      </tr>

      <!-- Footer -->
      <tr>
        <td style="padding:20px 32px;border-top:1px solid rgba(255,255,255,0.06);">
          <div style="font-size:11px;color:#334155;line-height:1.7;text-align:center;">
            This payslip was generated securely by Employee Tracker HRMS.<br/>
            Do not forward this email. If you have questions, contact your HR team.<br/>
            <span style="color:#1e293b;">© 2026 Employee Tracker HRMS · All rights reserved</span>
          </div>
        </td>
      </tr>

    </table>
  </td></tr>
</table>
</body>
</html>"#,
        period = htmlescape::encode_minimal(&data.period_label),
        emp_code = htmlescape::encode_minimal(&data.employee_code),
        name = htmlescape::encode_minimal(&data.full_name),
        gross = fmt_inr(data.gross_salary),
        net = fmt_inr(data.net_salary),
        total_ded = fmt_inr(total_deductions),
        eff = efficiency,
        dl_url = download_url,
        earning_rows = format!(
            "{}{}{}", 
            earning_row("Basic Pay", data.basic_pay),
            earning_row("HRA", data.hra),
            earning_row("Special Allowance", data.special_allowance),
        ),
        deduction_rows = format!(
            "{}{}{}{}{}",
            if data.lop_days > 0.0 {
                deduction_row(&format!("LOP ({:.1} days)", data.lop_days), data.lop_deduction)
            } else { String::new() },
            deduction_row("PF (Employee)", data.pf_employee),
            if data.esi_employee > 0.0 { deduction_row("ESI", data.esi_employee) } else { String::new() },
            if data.pt > 0.0 { deduction_row("Prof. Tax", data.pt) } else { String::new() },
            if data.tds > 0.0 { deduction_row("TDS", data.tds) } else { String::new() },
        ),
    )
}

fn earning_row(label: &str, amount: f64) -> String {
    format!(
        r#"<table width="100%" cellpadding="5" cellspacing="0">
          <tr>
            <td style="font-size:12px;color:#94a3b8;">{}</td>
            <td align="right" style="font-size:12px;color:#e2e8f0;">{}</td>
          </tr></table>"#,
        label,
        fmt_inr(amount)
    )
}

fn deduction_row(label: &str, amount: f64) -> String {
    format!(
        r#"<table width="100%" cellpadding="5" cellspacing="0">
          <tr>
            <td style="font-size:12px;color:#94a3b8;">{}</td>
            <td align="right" style="font-size:12px;color:#fca5a5;">-{}</td>
          </tr></table>"#,
        label,
        fmt_inr(amount)
    )
}

/// Expose the HTML renderer for the download endpoint (no SMTP involved).
pub fn render_html_for_download(data: &PayslipEmailData) -> String {
    render_payslip_html(data, "#")
}

/// Send a payslip email. Returns Ok(()) on SMTP acceptance.
/// Errors are logged by the caller into `email_log`.
pub async fn send_payslip_email(
    config: &SmtpConfig,
    recipient_email: &str,
    data: &PayslipEmailData,
    download_url: &str,
) -> Result<(), String> {
    let html_body = render_payslip_html(data, download_url);
    let text_body = format!(
        "Your {} payslip is ready.\n\nGross: {}\nNet Pay: {}\n\nDownload: {}",
        data.period_label,
        fmt_inr(data.gross_salary),
        fmt_inr(data.net_salary),
        download_url
    );

    let from_mailbox: Mailbox = format!("{} <{}>", config.from_name, config.username)
        .parse()
        .map_err(|e| format!("Invalid from address: {e}"))?;

    let to_mailbox: Mailbox = format!("{} <{}>", data.full_name, recipient_email)
        .parse()
        .map_err(|e| format!("Invalid to address: {e}"))?;

    let message = Message::builder()
        .from(from_mailbox)
        .to(to_mailbox)
        .subject(format!(
            "[Employee Tracker] Your {} Payslip is Ready 📄",
            data.period_label
        ))
        .multipart(
            MultiPart::alternative()
                .singlepart(
                    SinglePart::builder()
                        .header(ContentType::TEXT_PLAIN)
                        .body(text_body),
                )
                .singlepart(
                    SinglePart::builder()
                        .header(ContentType::TEXT_HTML)
                        .body(html_body),
                ),
        )
        .map_err(|e| format!("Failed to build email: {e}"))?;

    let creds = Credentials::new(config.username.clone(), config.password.clone());

    let mailer = AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host)
        .map_err(|e| format!("SMTP relay config error: {e}"))?
        .port(config.port)
        .credentials(creds)
        .build();

    mailer
        .send(message)
        .await
        .map_err(|e| format!("SMTP send error: {e}"))?;

    Ok(())
}

/// Send a leave-request notification to the manager/HR on submission
/// (Bug leave_bug §3). Non-blocking: the caller `tokio::spawn`s this and never
/// rolls back the leave on SMTP failure (fail-secure).
#[allow(clippy::too_many_arguments)]
pub async fn send_leave_notification_email(
    config: &SmtpConfig,
    recipient_email: &str,
    employee_name: &str,
    employee_code: &str,
    leave_type: &str,
    start_date: &str,
    end_date: &str,
    days: f64,
    reason: &str,
) -> Result<(), String> {
    let e = htmlescape::encode_minimal;
    let text_body = format!(
        "New leave request\n\nEmployee: {} ({})\nLeave Type: {}\nFrom: {}  To: {}\nTotal Days: {:.1}\nReason: {}\n",
        employee_name, employee_code, leave_type, start_date, end_date, days, reason
    );
    let html_body = format!(
        r#"<!DOCTYPE html>
<html><body style="margin:0;background:#0a0d14;font-family:'Segoe UI',system-ui,sans-serif;">
<table width="100%" cellpadding="0" cellspacing="0"><tr><td align="center" style="padding:32px 16px;">
  <table width="600" cellpadding="0" cellspacing="0" style="background:#111827;border:1px solid rgba(255,255,255,0.08);border-radius:18px;overflow:hidden;max-width:600px;">
    <tr><td style="background:linear-gradient(135deg,#00d4ff,#7c3aed);padding:24px 28px;">
      <div style="font-size:11px;letter-spacing:3px;color:rgba(255,255,255,0.7);text-transform:uppercase;">Employee Tracker HRMS</div>
      <div style="font-size:20px;font-weight:700;color:#fff;">New Leave Request — Action Needed</div>
    </td></tr>
    <tr><td style="padding:24px 28px;color:#e2e8f0;">
      <p style="font-size:14px;color:#94a3b8;margin:0 0 16px;">A team member has submitted a leave request for your review.</p>
      <table width="100%" cellpadding="8" cellspacing="0" style="font-size:13px;">
        <tr><td style="color:#64748b;width:40%;">Employee</td><td style="color:#f1f5f9;font-weight:600;">{name} <span style="font-family:monospace;color:#00d4ff;">({code})</span></td></tr>
        <tr><td style="color:#64748b;">Leave Type</td><td style="color:#f1f5f9;">{ltype}</td></tr>
        <tr><td style="color:#64748b;">Start Date</td><td style="color:#f1f5f9;font-family:monospace;">{start}</td></tr>
        <tr><td style="color:#64748b;">End Date</td><td style="color:#f1f5f9;font-family:monospace;">{end}</td></tr>
        <tr><td style="color:#64748b;">Total Days</td><td style="color:#00d4ff;font-weight:700;">{days:.1}</td></tr>
        <tr><td style="color:#64748b;" valign="top">Reason</td><td style="color:#cbd5e1;">{reason}</td></tr>
      </table>
    </td></tr>
    <tr><td style="padding:16px 28px;border-top:1px solid rgba(255,255,255,0.06);font-size:11px;color:#334155;text-align:center;">
      Sent securely by Employee Tracker HRMS · review &amp; approve in the portal
    </td></tr>
  </table>
</td></tr></table></body></html>"#,
        name = e(employee_name), code = e(employee_code), ltype = e(leave_type),
        start = e(start_date), end = e(end_date), days = days, reason = e(reason),
    );

    let from_mailbox: Mailbox = format!("{} <{}>", config.from_name, config.username)
        .parse()
        .map_err(|err| format!("Invalid from address: {err}"))?;
    let to_mailbox: Mailbox = recipient_email
        .parse()
        .map_err(|err| format!("Invalid to address: {err}"))?;

    let message = Message::builder()
        .from(from_mailbox)
        .to(to_mailbox)
        .subject(format!("[Employee Tracker] Leave Request — {employee_name} ({leave_type})"))
        .multipart(
            MultiPart::alternative()
                .singlepart(SinglePart::builder().header(ContentType::TEXT_PLAIN).body(text_body))
                .singlepart(SinglePart::builder().header(ContentType::TEXT_HTML).body(html_body)),
        )
        .map_err(|err| format!("Failed to build leave email: {err}"))?;

    let creds = Credentials::new(config.username.clone(), config.password.clone());
    let mailer = AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host)
        .map_err(|err| format!("SMTP relay config error: {err}"))?
        .port(config.port)
        .credentials(creds)
        .build();

    mailer.send(message).await.map_err(|err| format!("SMTP send error: {err}"))?;
    Ok(())
}

/// Send credential details upon conversion/onboarding.
pub async fn send_credentials_email(
    config: &SmtpConfig,
    recipient_email: &str,
    full_name: &str,
    employee_code: &str,
) -> Result<(), String> {
    let text_body = format!(
        "Welcome to Employee Tracker HRMS, {}!\n\nYour active employee account has been created.\nYour Login Credential (Employee Code) is: {}\n\nUse this code to login to the local-first application console.\n",
        full_name, employee_code
    );

    let html_body = format!(
        r#"<!DOCTYPE html>
<html>
<body style="background:#0a0d14;color:#f1f5f9;font-family:sans-serif;padding:32px;">
<div style="max-width:600px;margin:0 auto;background:#111827;border:1px solid #1f2937;border-radius:12px;padding:24px;">
  <h2 style="color:#00d4ff;margin-top:0;">Welcome to Employee Tracker HRMS!</h2>
  <p>Dear <strong>{}</strong>,</p>
  <p>Your active employee profile has been successfully generated.</p>
  <div style="background:#1e293b;border-radius:8px;padding:16px;margin:20px 0;border-left:4px solid #00d4ff;">
    <span style="font-size:12px;color:#94a3b8;display:block;text-transform:uppercase;margin-bottom:4px;">Your Employee Code Credentials</span>
    <strong style="font-size:20px;font-family:monospace;color:#fff;letter-spacing:1px;">{}</strong>
  </div>
  <p style="font-size:13px;color:#64748b;">Please use this code to sign in to the employee-tracker portal.</p>
</div>
</body>
</html>"#,
        htmlescape::encode_minimal(full_name),
        htmlescape::encode_minimal(employee_code)
    );

    let from_mailbox: Mailbox = format!("{} <{}>", config.from_name, config.username)
        .parse()
        .map_err(|e| format!("Invalid from address: {e}"))?;

    let to_mailbox: Mailbox = format!("{} <{}>", full_name, recipient_email)
        .parse()
        .map_err(|e| format!("Invalid to address: {e}"))?;

    let message = Message::builder()
        .from(from_mailbox)
        .to(to_mailbox)
        .subject("[Employee Tracker] Welcome! Your Login Credentials 🔑")
        .multipart(
            MultiPart::alternative()
                .singlepart(
                    SinglePart::builder()
                        .header(ContentType::TEXT_PLAIN)
                        .body(text_body),
                )
                .singlepart(
                    SinglePart::builder()
                        .header(ContentType::TEXT_HTML)
                        .body(html_body),
                ),
        )
        .map_err(|e| format!("Failed to build credentials email: {e}"))?;

    let creds = Credentials::new(config.username.clone(), config.password.clone());

    let mailer = AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host)
        .map_err(|e| format!("SMTP relay config error: {e}"))?
        .port(config.port)
        .credentials(creds)
        .build();

    mailer
        .send(message)
        .await
        .map_err(|e| format!("SMTP send error: {e}"))?;

    Ok(())
}

