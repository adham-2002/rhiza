use crate::detect::resolve_git_in_path;
use crate::operation::GitOperation;
use crate::trust::{STRIPPED_GIT_ENV_VARS, TargetRegistry, TrustError};
use crate::windows::ProcessJob;
use spidergit_domain::{IpcError, IpcErrorCode};
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use thiserror::Error;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const DEFAULT_MAX_STDOUT_BYTES: usize = 2 * 1024 * 1024;
pub const DEFAULT_MAX_STDERR_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    cancelled: Arc<AtomicBool>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Clone)]
pub struct RunConfig {
    pub timeout: Duration,
    pub max_stdout_bytes: usize,
    pub max_stderr_bytes: usize,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(8),
            max_stdout_bytes: DEFAULT_MAX_STDOUT_BYTES,
            max_stderr_bytes: DEFAULT_MAX_STDERR_BYTES,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutput {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub exit_code: Option<i32>,
    /// True when `stdout` was cut off at `RunConfig::max_stdout_bytes`. Not an error: the bytes
    /// present are still valid up to the cut point, and parsers are expected to degrade
    /// gracefully (e.g. `parse_status_porcelain_v2_z` marks `complete: false`) rather than treat
    /// this as corrupt data.
    pub stdout_truncated: bool,
    /// Same as `stdout_truncated`, for `stderr` at `RunConfig::max_stderr_bytes`.
    pub stderr_truncated: bool,
}

#[derive(Debug, Error)]
pub enum RunError {
    #[error(transparent)]
    Trust(#[from] TrustError),
    #[error("Git executable was not found on PATH")]
    GitMissing,
    #[error("Operation timed out")]
    TimedOut,
    #[error("Operation was cancelled")]
    Cancelled,
    #[error("Failed to launch process")]
    SpawnFailed,
}

impl RunError {
    pub fn to_ipc_error(&self) -> IpcError {
        match self {
            Self::Trust(TrustError::UnknownTarget | TrustError::MissingDirectory) => {
                IpcError::new(IpcErrorCode::Missing, self.to_string(), false)
            }
            Self::Trust(
                TrustError::UntrustedTarget
                | TrustError::QuarantinedConfig(_)
                | TrustError::BoundaryViolation,
            ) => IpcError::new(IpcErrorCode::Denied, self.to_string(), false),
            Self::Trust(TrustError::InvalidOperand(_)) => {
                IpcError::new(IpcErrorCode::InvalidInput, self.to_string(), false)
            }
            Self::GitMissing => IpcError::new(IpcErrorCode::Unavailable, self.to_string(), true),
            Self::TimedOut => IpcError::new(IpcErrorCode::Timeout, self.to_string(), true),
            Self::Cancelled => IpcError::new(IpcErrorCode::Cancelled, self.to_string(), false),
            Self::SpawnFailed => IpcError::new(IpcErrorCode::Internal, self.to_string(), true),
        }
    }
}

fn read_bounded<R: Read>(mut reader: R, limit: usize) -> (Vec<u8>, bool) {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    let mut truncated = false;
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if buf.len() < limit {
                    let take = (limit - buf.len()).min(n);
                    buf.extend_from_slice(&chunk[..take]);
                    if take < n {
                        truncated = true;
                    }
                } else {
                    truncated = true;
                }
            }
            Err(_) => break,
        }
    }
    (buf, truncated)
}

/// Resolves a trusted `git.exe` strictly from `PATH`, refusing any binary inside `checkout_dir`.
pub fn resolve_trusted_git(
    checkout_dir: &Path,
    path_override: Option<&OsStr>,
) -> Result<PathBuf, RunError> {
    let resolved = match path_override {
        Some(custom) => resolve_git_in_path(custom),
        None => std::env::var_os("PATH").and_then(|p| resolve_git_in_path(&p)),
    }
    .ok_or(RunError::GitMissing)?;

    let canonical_git = std::fs::canonicalize(&resolved).unwrap_or(resolved);
    let canonical_checkout =
        std::fs::canonicalize(checkout_dir).unwrap_or_else(|_| checkout_dir.to_path_buf());
    if canonical_git.starts_with(&canonical_checkout) {
        return Err(RunError::Trust(TrustError::BoundaryViolation));
    }

    Ok(canonical_git)
}

/// Runs a trusted executable with argv array, hidden console, closed stdin, Windows Job Object,
/// concurrent bounded stdout/stderr pipe readers, and timeout/cancellation handling.
pub fn run_process_bounded(
    executable: &Path,
    args: &[String],
    cwd: &Path,
    config: &RunConfig,
    cancel: &CancelToken,
) -> Result<RunOutput, RunError> {
    if cancel.is_cancelled() {
        return Err(RunError::Cancelled);
    }

    let mut cmd = Command::new(executable);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never");

    for var in STRIPPED_GIT_ENV_VARS {
        cmd.env_remove(var);
    }

    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(|_| RunError::SpawnFailed)?;
    let job = ProcessJob::create_and_assign(&child).ok();

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let max_out = config.max_stdout_bytes;
    let max_err = config.max_stderr_bytes;

    let out_handle = thread::spawn(move || {
        stdout_pipe
            .map(|p| read_bounded(p, max_out))
            .unwrap_or_else(|| (Vec::new(), false))
    });
    let err_handle = thread::spawn(move || {
        stderr_pipe
            .map(|p| read_bounded(p, max_err))
            .unwrap_or_else(|| (Vec::new(), false))
    });

    let start = Instant::now();
    let exit_status = loop {
        if cancel.is_cancelled() {
            if let Some(ref j) = job {
                j.terminate_all();
            }
            let _ = child.kill();
            let _ = child.wait();
            let _ = out_handle.join();
            let _ = err_handle.join();
            return Err(RunError::Cancelled);
        }

        if start.elapsed() >= config.timeout {
            if let Some(ref j) = job {
                j.terminate_all();
            }
            let _ = child.kill();
            let _ = child.wait();
            let _ = out_handle.join();
            let _ = err_handle.join();
            return Err(RunError::TimedOut);
        }

        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            Err(_) => {
                if let Some(ref j) = job {
                    j.terminate_all();
                }
                let _ = child.kill();
                let _ = child.wait();
                let _ = out_handle.join();
                let _ = err_handle.join();
                return Err(RunError::SpawnFailed);
            }
        }
    };

    let (stdout, stdout_truncated) = out_handle.join().unwrap_or_else(|_| (Vec::new(), true));
    let (stderr, stderr_truncated) = err_handle.join().unwrap_or_else(|_| (Vec::new(), true));

    // Truncation is reported, not treated as failure: the bytes up to the safety bound are still
    // valid and useful (e.g. the porcelain-v2 parser already degrades a cut-off trailing record
    // into `complete: false` rather than garbage), so a genuinely large repository stays
    // readable instead of becoming permanently "corrupt" the moment its output crosses a fixed
    // byte limit. Callers that need the full, untruncated output can check the flags.
    Ok(RunOutput {
        stdout,
        stderr,
        exit_code: exit_status.code(),
        stdout_truncated,
        stderr_truncated,
    })
}

/// Primary typed entry point for running a named Git operation against a registered checkout ID.
pub fn run_git_operation(
    registry: &TargetRegistry,
    target_id: &str,
    operation: &GitOperation,
    config: &RunConfig,
    cancel: &CancelToken,
) -> Result<RunOutput, RunError> {
    let checkout_dir = registry.verify_for_execution(target_id)?;
    let args = operation.to_argv()?;
    let git_bin = resolve_trusted_git(&checkout_dir, None)?;
    run_process_bounded(&git_bin, &args, &checkout_dir, config, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trust::RegisteredTarget;
    use spidergit_domain::TrustState;

    fn make_temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "spidergit-runner-{label}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn rejects_unknown_untrusted_hostile_config_and_option_remote() {
        let root = make_temp_dir("trust");
        let untrusted_dir = root.join("untrusted");
        let hostile_dir = root.join("hostile");
        std::fs::create_dir_all(untrusted_dir.join(".git")).expect("untrusted .git");
        std::fs::create_dir_all(hostile_dir.join(".git")).expect("hostile .git");
        std::fs::write(
            hostile_dir.join(".git").join("config"),
            "[core]\n\tfsmonitor = evil.exe\n",
        )
        .expect("write hostile config");

        let mut registry = TargetRegistry::default();
        registry.register(RegisteredTarget {
            id: "u1".to_string(),
            root_canonical: root.clone(),
            checkout_path: untrusted_dir,
            trust: TrustState::Untrusted,
            common_git_dir_key: None,
        });
        registry.register(RegisteredTarget {
            id: "h1".to_string(),
            root_canonical: root.clone(),
            checkout_path: hostile_dir,
            trust: TrustState::Trusted,
            common_git_dir_key: None,
        });

        let cfg = RunConfig::default();
        let cancel = CancelToken::new();

        // Unknown ID
        let err = run_git_operation(
            &registry,
            "missing-id",
            &GitOperation::StatusPorcelainV2,
            &cfg,
            &cancel,
        )
        .unwrap_err();
        assert!(matches!(err, RunError::Trust(TrustError::UnknownTarget)));

        // Untrusted target
        let err = run_git_operation(
            &registry,
            "u1",
            &GitOperation::StatusPorcelainV2,
            &cfg,
            &cancel,
        )
        .unwrap_err();
        assert!(matches!(err, RunError::Trust(TrustError::UntrustedTarget)));

        // Hostile config
        let err = run_git_operation(
            &registry,
            "h1",
            &GitOperation::StatusPorcelainV2,
            &cfg,
            &cancel,
        )
        .unwrap_err();
        assert!(matches!(
            err,
            RunError::Trust(TrustError::QuarantinedConfig(_))
        ));

        // Option-like remote rejected before process launch
        let op = GitOperation::LsRemote {
            remote: "--upload-pack=calc.exe".to_string(),
        };
        assert!(matches!(op.to_argv(), Err(TrustError::InvalidOperand(_))));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn rejects_replaced_junction_escape() {
        let root = make_temp_dir("junc-root");
        let outside = make_temp_dir("junc-outside");
        let link_path = root.join("escaped");

        let status = Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                link_path.to_str().unwrap(),
                outside.to_str().unwrap(),
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .expect("create junction");
        assert!(status.success(), "mklink /J failed");

        let mut registry = TargetRegistry::default();
        registry.register(RegisteredTarget {
            id: "j1".to_string(),
            root_canonical: root.clone(),
            checkout_path: link_path.clone(),
            trust: TrustState::Trusted,
            common_git_dir_key: None,
        });

        let err = registry.verify_for_execution("j1").unwrap_err();
        assert_eq!(err, TrustError::BoundaryViolation);

        let _ = std::fs::remove_dir(&link_path);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[cfg(windows)]
    #[test]
    fn dual_pipe_drain_truncation_timeout_and_cancel_are_distinct() {
        let cwd = make_temp_dir("pipes");
        let cmd_exe = PathBuf::from(r"C:\Windows\System32\cmd.exe");

        // 1. Both stdout and stderr drain concurrently without deadlock.
        let out = run_process_bounded(
            &cmd_exe,
            &[
                "/C".to_string(),
                "echo hello-out & echo hello-err 1>&2".to_string(),
            ],
            &cwd,
            &RunConfig::default(),
            &CancelToken::new(),
        )
        .expect("dual pipe run");
        assert!(String::from_utf8_lossy(&out.stdout).contains("hello-out"));
        assert!(String::from_utf8_lossy(&out.stderr).contains("hello-err"));

        // 2. Oversized output is reported via `stdout_truncated`, not a hard failure: the bytes
        // up to the bound are still returned, capped exactly at the configured limit.
        let tiny_cfg = RunConfig {
            timeout: Duration::from_secs(5),
            max_stdout_bytes: 4,
            max_stderr_bytes: 1024,
        };
        let truncated_out = run_process_bounded(
            &cmd_exe,
            &["/C".to_string(), "echo 0123456789".to_string()],
            &cwd,
            &tiny_cfg,
            &CancelToken::new(),
        )
        .expect("oversized output is a successful, truncated result");
        assert!(truncated_out.stdout_truncated);
        assert!(!truncated_out.stderr_truncated);
        assert_eq!(truncated_out.stdout.len(), 4);

        // 3. Timeout kills process and sleeping descendant via Job Object.
        let fast_timeout = RunConfig {
            timeout: Duration::from_millis(250),
            max_stdout_bytes: 4096,
            max_stderr_bytes: 4096,
        };
        let err = run_process_bounded(
            &cmd_exe,
            &[
                "/C".to_string(),
                "start /B ping -n 10 127.0.0.1 >nul & ping -n 10 127.0.0.1 >nul".to_string(),
            ],
            &cwd,
            &fast_timeout,
            &CancelToken::new(),
        )
        .unwrap_err();
        assert!(matches!(err, RunError::TimedOut));

        // 4. Pre-cancelled token returns Cancelled distinctly from TimedOut.
        let cancel = CancelToken::new();
        cancel.cancel();
        let err = run_process_bounded(
            &cmd_exe,
            &["/C".to_string(), "echo should-not-run".to_string()],
            &cwd,
            &RunConfig::default(),
            &cancel,
        )
        .unwrap_err();
        assert!(matches!(err, RunError::Cancelled));

        let _ = std::fs::remove_dir_all(&cwd);
    }
}
