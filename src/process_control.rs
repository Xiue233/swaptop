use std::{io, process::Command};

pub fn kill_process(pid: u32) -> io::Result<()> {
    #[cfg(unix)]
    let mut command = {
        let mut command = Command::new("kill");
        command.arg("-TERM").arg(pid.to_string());
        command
    };

    #[cfg(windows)]
    let mut command = {
        let mut command = Command::new("taskkill");
        command.arg("/PID").arg(pid.to_string()).arg("/F");
        command
    };

    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        return Err(io::Error::other(
            "process termination is unsupported on this platform",
        ));
    }

    let output = command.output()?;
    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let detail = if stderr.is_empty() {
        format!("exit status {}", output.status)
    } else {
        stderr
    };

    Err(io::Error::other(format!(
        "failed to terminate pid {pid}: {detail}"
    )))
}
