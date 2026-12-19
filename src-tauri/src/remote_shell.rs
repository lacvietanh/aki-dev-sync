use std::collections::HashMap;
use std::io::{Read, Write};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::system::create_command;

/// Hard ceiling for any `ssh host sh` call.
pub(crate) const REMOTE_SCRIPT_TIMEOUT_SECS: u64 = 30;

/// Hard LOCAL ceiling for the statusline probe/apply calls specifically.
pub(crate) const STATUSLINE_TIMEOUT_SECS: u64 = 5;

/// The self-timeout embedded in [`bounded_remote_sh`]'s wrapper.
pub(crate) const STATUSLINE_REMOTE_BOUND_SECS: u64 = 4;

#[derive(Clone, Copy)]
pub(crate) enum Shell {
    Plain,
    Bounded(u64),
}

/// Sends `script` to `ssh host sh` via stdin and returns the combined output.
pub(crate) fn run_remote_script(host: &str, script: &str) -> Result<Output, String> {
    run_remote_shell(host, Shell::Plain, "", script, REMOTE_SCRIPT_TIMEOUT_SECS)
}

/// Like [`run_remote_script`], but for statusline customizer's probe/apply calls.
pub(crate) fn run_remote_script_bounded(host: &str, script: &str) -> Result<Output, String> {
    run_remote_shell(
        host,
        Shell::Bounded(STATUSLINE_REMOTE_BOUND_SECS),
        "",
        script,
        STATUSLINE_TIMEOUT_SECS,
    )
}

/// Kills the remote/local process if it overruns `timeout_secs`, returning an explicit timeout error instead of blocking forever.
pub(crate) fn run_remote_shell(
    host: &str,
    shell: Shell,
    preamble: &str,
    script: &str,
    timeout_secs: u64,
) -> Result<Output, String> {
    // Bounded runs are user actions capped at seconds; queueing them behind a background poll stalled Apply for up to its 30s cap.
    let host_mutex = host_lock(host);
    let _host_guard = match shell {
        Shell::Plain => Some(host_mutex.lock().unwrap_or_else(|e| e.into_inner())),
        Shell::Bounded(_) => None,
    };

    let local = is_local_host(host);
    let mut child = spawn_shell(shell, host, local).map_err(|e| {
        format!(
            "Failed to spawn {}: {}",
            if local { "local process" } else { "SSH" },
            e
        )
    })?;

    let mut out_pipe = child.stdout.take().ok_or("stdout pipe missing")?;
    let mut err_pipe = child.stderr.take().ok_or("stderr pipe missing")?;
    let out_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = out_pipe.read_to_end(&mut buf);
        buf
    });
    let err_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = err_pipe.read_to_end(&mut buf);
        buf
    });

    if let Some(mut stdin) = child.stdin.take() {
        if !preamble.is_empty() {
            stdin
                .write_all(preamble.as_bytes())
                .map_err(|e| format!("Failed to write to stdin: {}", e))?;
        }
        stdin
            .write_all(script.as_bytes())
            .map_err(|e| format!("Failed to write to stdin: {}", e))?;
    }

    let status = match wait_within(&mut child, Duration::from_secs(timeout_secs)) {
        Ok(ChildEnd::Exited(s)) => s,
        Ok(ChildEnd::TimedOut) => {
            return Err(format!(
                "script timed out after {}s (killed) host={}",
                timeout_secs, host
            ));
        }
        Err(e) => return Err(format!("Failed to poll script: {}", e)),
    };

    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

pub(crate) enum ChildEnd {
    Exited(ExitStatus),
    /// Killed and reaped at the limit.
    TimedOut,
}

/// Waits for `child` up to `limit`; past it the child is killed and reaped, so the caller never leaves a process behind.
pub(crate) fn wait_within(child: &mut Child, limit: Duration) -> std::io::Result<ChildEnd> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(ChildEnd::Exited(status));
        }
        if start.elapsed() >= limit {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(ChildEnd::TimedOut);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn spawn_shell(shell: Shell, host: &str, local: bool) -> std::io::Result<std::process::Child> {
    let mut cmd = match (shell, local) {
        (Shell::Plain, true) => create_command("sh"),
        (Shell::Plain, false) => polling_ssh(host, "sh"),
        (Shell::Bounded(secs), true) => {
            let mut c = create_command("sh");
            c.arg("-c").arg(bounded_remote_sh(secs));
            c
        }
        (Shell::Bounded(secs), false) => polling_ssh(host, &bounded_remote_sh(secs)),
    };
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
}

pub(crate) fn host_lock(host: &str) -> Arc<Mutex<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<String, Arc<Mutex<()>>>>> = OnceLock::new();
    let registry = LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = registry.lock().unwrap_or_else(|e| e.into_inner());
    map.entry(host.to_string())
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

pub(crate) fn is_local_host(host: &str) -> bool {
    host == "local" || host == "localhost"
}

pub(crate) fn polling_ssh(host: &str, remote_cmd: &str) -> Command {
    let mut c = Command::new("ssh");
    c.args([
        "-o",
        "BatchMode=yes",
        "-o",
        "ConnectTimeout=10",
        "-o",
        "ServerAliveInterval=5",
        "-o",
        "ServerAliveCountMax=3",
        host,
        remote_cmd,
    ]);
    c
}

fn bounded_remote_sh(timeout_secs: u64) -> String {
    format!(
        r#"if command -v timeout >/dev/null 2>&1; then exec timeout -k 1 {t} sh
elif command -v gtimeout >/dev/null 2>&1; then exec gtimeout -k 1 {t} sh
elif command -v perl >/dev/null 2>&1; then exec perl -e 'alarm shift; exec "sh"' {t}
else
  printf '[SHELL:bounded_remote_sh] WARNING no timeout/gtimeout/perl on this host - running unbounded\n' >&2
  exec sh
fi"#,
        t = timeout_secs
    )
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn a_child_past_the_limit_is_killed_and_reaped() {
        let mut child = Command::new("sleep").arg("120").spawn().unwrap();
        let pid = child.id().to_string();

        let end = wait_within(&mut child, Duration::from_millis(200)).unwrap();

        assert!(matches!(end, ChildEnd::TimedOut));
        let alive = Command::new("kill").args(["-0", &pid]).stderr(Stdio::null()).status().unwrap().success();
        assert!(!alive, "the child (pid {}) is still there", pid);
    }

    #[test]
    fn a_local_shell_sees_the_macos_install_dirs_in_both_modes() {
        for shell in [Shell::Plain, Shell::Bounded(4)] {
            let out = run_remote_shell("local", shell, "", "printf '%s' \"$PATH\"", 5).expect("local sh ran");
            let path = String::from_utf8_lossy(&out.stdout).to_string();
            assert!(
                path.starts_with("/opt/homebrew/bin:/usr/local/bin:"),
                "local shell PATH lacks the seeded install dirs: {}",
                path
            );
        }
    }
}
