//! Process execution helpers for [`super::AppControlCommand`] (DIP boundary).

use std::path::Path;
use std::process::Command;

/// Result of running a shell command inside a workspace root.
#[derive(Debug, Clone)]
pub struct ShellCommandOutput {
    /// Exit code if the process exited normally.
    pub exit_code: Option<i32>,
    /// Captured standard output.
    pub stdout: String,
    /// Captured standard error.
    pub stderr: String,
}

/// Compiles a Typst entry file inside `ws_root` to `out_pdf`.
///
/// # Errors
///
/// Returns an error description if `typst` cannot be invoked or exits non-zero.
pub fn compile_typst_to_pdf(ws_root: &Path, entry: &Path, out_pdf: &Path) -> Result<(), String> {
    let status = Command::new("typst")
        .arg("compile")
        .arg("--root")
        .arg(ws_root)
        .arg(ws_root.join(entry))
        .arg(out_pdf)
        .output()
        .map_err(|e| format!("Failed to invoke typst: {e}"))?;
    if status.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&status.stderr).into_owned())
    }
}

/// Runs `git status --short --branch` inside `ws_root`.
///
/// # Errors
///
/// Returns an error if `git` cannot be invoked.
pub fn run_git_status(ws_root: &Path) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(ws_root)
        .args(["status", "--short", "--branch"])
        .output()
        .map_err(|e| format!("git status failed: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Runs `git diff` inside `ws_root` (optionally scoped to `path`).
///
/// # Errors
///
/// Returns an error if `git` cannot be invoked.
pub fn run_git_diff(ws_root: &Path, path: Option<&str>) -> Result<String, String> {
    let mut command = Command::new("git");
    command.arg("-C").arg(ws_root).arg("diff");
    if let Some(p) = path {
        command.arg("--").arg(p);
    }
    let out = command
        .output()
        .map_err(|e| format!("git diff failed: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Creates and checks out a new git branch inside `ws_root`.
///
/// # Errors
///
/// Returns an error if `git checkout -b` fails.
pub fn run_git_checkout_new_branch(ws_root: &Path, branch: &str) -> Result<(), String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(ws_root)
        .args(["checkout", "-b", branch])
        .output()
        .map_err(|e| format!("git checkout -b failed: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).into_owned())
    }
}

/// Executes a shell command in `ws_root` using the host OS shell.
///
/// # Errors
///
/// Returns an error if spawning the shell fails.
pub fn run_shell_command(ws_root: &Path, command: &str) -> Result<ShellCommandOutput, String> {
    #[cfg(windows)]
    let out = Command::new("cmd")
        .args(["/C", command])
        .current_dir(ws_root)
        .output();
    #[cfg(not(windows))]
    let out = Command::new("sh")
        .args(["-lc", command])
        .current_dir(ws_root)
        .output();
    let out = out.map_err(|e| format!("Failed to run command: {e}"))?;
    Ok(ShellCommandOutput {
        exit_code: out.status.code(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}
