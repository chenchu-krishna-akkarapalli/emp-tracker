use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct TtyCommandOptions {
    pub timeout_secs: f64,
    pub initial_delay_secs: f64,
    pub script_char_delay_secs: f64,
    pub script_line_delay_secs: f64,
    pub working_directory: Option<PathBuf>,
    pub extra_args: Vec<String>,
    pub idle_timeout_secs: Option<f64>,
    pub send_on_substring: Option<(String, String)>,
    pub env: HashMap<String, String>,
}

impl TtyCommandOptions {
    pub fn new() -> Self {
        Self {
            timeout_secs: 10.0,
            initial_delay_secs: 0.0,
            script_char_delay_secs: 0.0,
            script_line_delay_secs: 0.0,
            working_directory: None,
            extra_args: Vec::new(),
            idle_timeout_secs: None,
            send_on_substring: None,
            env: HashMap::new(),
        }
    }

    pub fn with_timeout(mut self, timeout: f64) -> Self {
        self.timeout_secs = timeout;
        self
    }

    pub fn with_initial_delay(mut self, delay: f64) -> Self {
        self.initial_delay_secs = delay;
        self
    }

    pub fn with_script_char_delay(mut self, delay: f64) -> Self {
        self.script_char_delay_secs = delay;
        self
    }

    pub fn with_script_line_delay(mut self, delay: f64) -> Self {
        self.script_line_delay_secs = delay;
        self
    }

    pub fn with_working_directory(mut self, dir: PathBuf) -> Self {
        self.working_directory = Some(dir);
        self
    }

    pub fn with_extra_args(mut self, args: Vec<String>) -> Self {
        self.extra_args = args;
        self
    }

    pub fn with_idle_timeout(mut self, timeout: f64) -> Self {
        self.idle_timeout_secs = Some(timeout);
        self
    }

    pub fn with_send_on_substring(mut self, trigger: &str, keys: &str) -> Self {
        self.send_on_substring = Some((trigger.to_string(), keys.to_string()));
        self
    }
}

pub struct TtyCommandResult {
    pub text: String,
}

#[derive(Debug)]
pub enum TtyCommandError {
    TimedOut,
    Other(String),
}

impl std::fmt::Display for TtyCommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TtyCommandError::TimedOut => write!(f, "Tty command timed out"),
            TtyCommandError::Other(s) => write!(f, "Tty command error: {}", s),
        }
    }
}

impl std::error::Error for TtyCommandError {}

pub struct TtyCommandRunner;

impl TtyCommandRunner {
    pub fn new() -> Self {
        Self
    }

    pub fn enriched_environment() -> HashMap<String, String> {
        let mut env = HashMap::new();
        // Inherit standard environment variables
        for var in ["PATH", "APPDATA", "LOCALAPPDATA", "USERPROFILE", "HOME", "TERM"] {
            if let Ok(val) = std::env::var(var) {
                env.insert(var.to_string(), val);
            }
        }
        env
    }

    pub fn run(
        &self,
        command: &str,
        script: &str,
        options: TtyCommandOptions,
    ) -> Result<TtyCommandResult, TtyCommandError> {
        use std::process::{Command, Stdio};
        use std::io::Write;

        let mut cmd = Command::new(command);
        cmd.args(&options.extra_args);

        if let Some(ref dir) = options.working_directory {
            cmd.current_dir(dir);
        }

        for (k, v) in &options.env {
            cmd.env(k, v);
        }

        cmd.stdin(Stdio::piped());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|e| TtyCommandError::Other(e.to_string()))?;

        if !script.is_empty() {
            if let Some(mut stdin) = child.stdin.take() {
                let mut full_script = script.to_string();
                if !full_script.ends_with('\n') {
                    full_script.push('\n');
                }
                let _ = stdin.write_all(full_script.as_bytes());
                // Write exit/quit command as backup to prevent blocking
                let _ = stdin.write_all(b"\n/exit\nexit\n");
                let _ = stdin.flush();
            }
        }

        // Wait with a timeout (or read stdout/stderr)
        let output = child.wait_with_output().map_err(|e| TtyCommandError::Other(e.to_string()))?;
        
        let stdout_str = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr_str = String::from_utf8_lossy(&output.stderr).to_string();
        
        let mut combined = stdout_str;
        if !stderr_str.is_empty() {
            combined.push_str("\n");
            combined.push_str(&stderr_str);
        }

        Ok(TtyCommandResult { text: combined })
    }
}
