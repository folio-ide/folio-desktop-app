//! Cancelable `git clone --progress` runner, destination collision helpers,
//! and semantic error classification for US069 ("Traer un proyecto desde GitHub").

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

/// Progress sample parsed from `git clone --progress` stderr output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloneProgress {
    /// Current object/delta count completed.
    pub received: usize,
    /// Total object/delta count reported by Git.
    pub total: usize,
    /// Percentage (`0..=100`).
    pub percent: u8,
    /// Stage label reported by Git (e.g. `"Receiving objects"`, `"Resolving deltas"`).
    pub stage: String,
}

/// Semantic classification for clone failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloneErrorKind {
    /// Network drop, DNS error, timeout, or unreachable host.
    Network,
    /// Private repository requiring authentication / sign-in.
    AuthRequired,
    /// Authenticated account lacks permission (`403` / denied).
    AccessDenied,
    /// Target directory already exists and will not be overwritten.
    TargetExists,
    /// Malformed or empty repository URL.
    InvalidUrl,
    /// User cancelled the download; partial directory was cleaned up.
    Cancelled,
    /// Any other Git failure.
    Other,
}

/// Structured error returned by [`clone_repository_with_progress`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloneError {
    /// Classified error category.
    pub kind: CloneErrorKind,
    /// Human-readable diagnostic message from Git or validation.
    pub message: String,
}

impl CloneError {
    /// Creates a new [`CloneError`].
    #[must_use]
    pub fn new(kind: CloneErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

/// Extracts a clean folder name from a Git HTTPS/SSH URL.
#[must_use]
pub fn infer_repo_name(url: &str) -> Option<String> {
    let trimmed = url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let last = trimmed.rsplit(['/', ':']).next()?.trim();
    let stem = last.strip_suffix(".git").unwrap_or(last).trim();
    if stem.is_empty() || stem.contains(' ') {
        return None;
    }
    Some(stem.to_owned())
}

/// Returns `parent/name` if free, otherwise suggests `parent/name-2`, `parent/name-3`, …
#[must_use]
pub fn suggest_free_dir(parent: &Path, name: &str) -> PathBuf {
    let base = parent.join(name);
    if !base.exists() {
        return base;
    }
    for n in 2..=999 {
        let candidate = parent.join(format!("{name}-{n}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    parent.join(format!("{name}-copy"))
}

/// Returns `true` when `repo_root` already contains a Folio project manifest.
#[must_use]
pub fn is_folio_project(repo_root: &Path) -> bool {
    repo_root.join(".folio").join("config.toml").is_file() || repo_root.join("doc.toml").is_file()
}

/// Parses a single `git clone --progress` stderr line (splitting on `\r` or `\n`).
#[must_use]
pub fn parse_clone_progress(line: &str) -> Option<CloneProgress> {
    let clean = line.trim();
    let (stage, rest) = clean.split_once(':')?;
    let pct_idx = rest.find('%')?;
    let pct_str = rest[..pct_idx].trim().rsplit_once(' ').map_or(rest[..pct_idx].trim(), |(_, p)| p);
    let percent = pct_str.parse::<u8>().ok()?.min(100);

    let (received, total) = if let (Some(open), Some(close)) = (rest.find('('), rest.find(')'))
        && close > open
        && let Some((a, b)) = rest[open + 1..close].split_once('/')
    {
        (
            a.trim().parse::<usize>().unwrap_or(0),
            b.trim().parse::<usize>().unwrap_or(0),
        )
    } else {
        (usize::from(percent), 100)
    };

    Some(CloneProgress {
        received,
        total,
        percent,
        stage: stage.trim().to_owned(),
    })
}

/// Classifies raw `git clone` stderr text into a semantic [`CloneErrorKind`].
#[must_use]
pub fn classify_clone_error(stderr: &str) -> CloneErrorKind {
    let lower = stderr.to_ascii_lowercase();
    if lower.contains("403")
        || lower.contains("permission denied")
        || lower.contains("denied to")
        || lower.contains("access denied")
    {
        CloneErrorKind::AccessDenied
    } else if lower.contains("authentication failed")
        || lower.contains("could not read username")
        || lower.contains("could not read password")
        || lower.contains("terminal prompts disabled")
        || lower.contains("repository not found")
        || lower.contains("401")
    {
        CloneErrorKind::AuthRequired
    } else if lower.contains("could not resolve host")
        || lower.contains("failed to connect")
        || lower.contains("connection reset")
        || lower.contains("network is unreachable")
        || lower.contains("timed out")
        || lower.contains("early eof")
        || lower.contains("remote end hung up")
    {
        CloneErrorKind::Network
    } else if lower.contains("already exists and is not an empty directory") {
        CloneErrorKind::TargetExists
    } else if lower.contains("does not appear to be a git repository")
        || lower.contains("unsupported protocol")
    {
        CloneErrorKind::InvalidUrl
    } else {
        CloneErrorKind::Other
    }
}

/// Clones `url` into `dest` with live progress reporting, cancel support,
/// and automatic cleanup of partial directories on failure or cancellation.
///
/// # Errors
///
/// Returns a classified [`CloneError`] if validation fails, the clone is cancelled,
/// or `git clone` exits with a non-zero status.
pub fn clone_repository_with_progress(
    url: &str,
    dest: &Path,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(CloneProgress),
) -> Result<(), CloneError> {
    let trimmed = url.trim();
    if trimmed.is_empty() || infer_repo_name(trimmed).is_none() {
        return Err(CloneError::new(
            CloneErrorKind::InvalidUrl,
            "Invalid repository URL",
        ));
    }
    if dest.exists() {
        return Err(CloneError::new(
            CloneErrorKind::TargetExists,
            format!("Target directory already exists: {}", dest.display()),
        ));
    }
    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|err| {
            CloneError::new(CloneErrorKind::Other, format!("Cannot create parent folder: {err}"))
        })?;
    }

    let mut child = Command::new("git")
        .env("LC_ALL", "C")
        .env("GIT_TERMINAL_PROMPT", "0")
        .arg("clone")
        .arg("--progress")
        .arg("--")
        .arg(trimmed)
        .arg(dest)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| CloneError::new(CloneErrorKind::Other, format!("Failed to run git: {err}")))?;

    let mut stderr_log = String::new();
    if let Some(stderr) = child.stderr.take() {
        let mut reader = BufReader::new(stderr);
        let mut buf = Vec::with_capacity(256);
        while let Ok(n) = reader.read_until(b'\r', &mut buf) {
            if n == 0 {
                break;
            }
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                let _ = std::fs::remove_dir_all(dest);
                return Err(CloneError::new(
                    CloneErrorKind::Cancelled,
                    "Clone cancelled",
                ));
            }
            let chunk = String::from_utf8_lossy(&buf);
            for part in chunk.split('\n') {
                let line = part.trim();
                if line.is_empty() {
                    continue;
                }
                if let Some(progress) = parse_clone_progress(line) {
                    on_progress(progress);
                } else {
                    stderr_log.push_str(line);
                    stderr_log.push('\n');
                }
            }
            buf.clear();
        }
    }

    let status = child
        .wait()
        .map_err(|err| CloneError::new(CloneErrorKind::Other, format!("Failed waiting for git: {err}")))?;

    if cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_dir_all(dest);
        return Err(CloneError::new(
            CloneErrorKind::Cancelled,
            "Clone cancelled",
        ));
    }

    if !status.success() {
        if dest.exists() {
            let _ = std::fs::remove_dir_all(dest);
        }
        let kind = classify_clone_error(&stderr_log);
        let msg = stderr_log.trim().to_owned();
        let message = if msg.is_empty() {
            format!("git clone exited with status {status}")
        } else {
            msg
        };
        return Err(CloneError::new(kind, message));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infers_repo_name_from_https_and_ssh() {
        assert_eq!(
            infer_repo_name("https://github.com/folio-ide/ventilacion.git").as_deref(),
            Some("ventilacion")
        );
        assert_eq!(
            infer_repo_name("git@github.com:folio-ide/paper-sensores.git").as_deref(),
            Some("paper-sensores")
        );
        assert_eq!(
            infer_repo_name("https://github.com/folio-ide/informe/").as_deref(),
            Some("informe")
        );
        assert_eq!(infer_repo_name("   "), None);
    }

    #[test]
    fn suggests_free_sibling_directory_when_target_exists() {
        let tmp = std::env::temp_dir().join(format!(
            "folio-vcs-clone-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("ventilacion")).unwrap();
        assert_eq!(
            suggest_free_dir(&tmp, "ventilacion"),
            tmp.join("ventilacion-2")
        );
        std::fs::create_dir_all(tmp.join("ventilacion-2")).unwrap();
        assert_eq!(
            suggest_free_dir(&tmp, "ventilacion"),
            tmp.join("ventilacion-3")
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn parses_git_progress_lines() {
        let p = parse_clone_progress("Receiving objects:  67% (16/24), 1.2 MiB | 500 KiB/s")
            .unwrap();
        assert_eq!(p.stage, "Receiving objects");
        assert_eq!(p.percent, 67);
        assert_eq!(p.received, 16);
        assert_eq!(p.total, 24);
    }

    #[test]
    fn classifies_auth_access_and_network_errors() {
        assert_eq!(
            classify_clone_error("fatal: could not read Username for 'https://github.com': terminal prompts disabled"),
            CloneErrorKind::AuthRequired
        );
        assert_eq!(
            classify_clone_error("remote: Permission to org/repo.git denied to mateor. fatal: unable to access ... 403"),
            CloneErrorKind::AccessDenied
        );
        assert_eq!(
            classify_clone_error("fatal: unable to access ... Could not resolve host: github.com"),
            CloneErrorKind::Network
        );
    }
}
