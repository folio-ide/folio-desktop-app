mod archive;
mod registry;
pub use registry::{
    AcpInstallRequirements, acp_agent_icon_file, cache_acp_registry_icons, fetch_acp_registry,
    current_target_key, folio_acp_root, inspect_acp_install_requirements, installed_acp_version,
    resolve_installed_acp_command, zed_acp_root,
};

use std::collections::BTreeMap;
use std::fs;
use std::io::Read as _;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use folio_kernel::DomainError;
use super::models::{AcpCompatibility, AcpRegistryAgent, AcpResolvedCommand};
pub(super) use archive::{AcpArchiveKind, detect_archive_kind};
use archive::extract_archive;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Stage of an in-progress ACP agent installation.
pub enum AcpInstallStage {
    /// Connecting to the download server or preparing the package runner.
    Connecting,
    /// Streaming the archive or binary payload.
    Downloading,
    /// Extracting the downloaded archive.
    Extracting,
    /// Verifying the executable and cleaning up older versions.
    Verifying,
}

/// Live progress snapshot reported while installing an ACP agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcpInstallProgress {
    /// Current installation stage.
    pub stage: AcpInstallStage,
    /// Bytes downloaded so far.
    pub downloaded_bytes: u64,
    /// Total expected bytes (`Content-Length`), when known.
    pub total_bytes: Option<u64>,
}

/// Installs or updates an agent from the ACP Registry into `~/.local/share/folio/acp-registry/<id>`.
///
/// # Errors
///
/// Returns [`DomainError`] on unsupported target, download failure, or extraction error.
pub fn install_acp_agent(agent: &AcpRegistryAgent) -> Result<AcpResolvedCommand, DomainError> {
    install_acp_agent_with_progress(agent, |_| {})
}

/// Returns total disk size in bytes currently used by a Folio-managed ACP agent.
#[must_use]
pub fn acp_agent_installed_size_bytes(agent_id: &str) -> u64 {
    fn dir_size(path: &Path) -> u64 {
        let Ok(entries) = fs::read_dir(path) else {
            return 0;
        };
        let mut total: u64 = 0;
        for entry in entries.flatten() {
            let p = entry.path();
            if let Ok(meta) = entry.metadata() {
                if meta.is_dir() {
                    total = total.saturating_add(dir_size(&p));
                } else if meta.is_file() {
                    total = total.saturating_add(meta.len());
                }
            }
        }
        total
    }
    dir_size(&folio_acp_root().join(agent_id))
}

/// Installs or updates an agent from the ACP Registry, reporting live progress snapshots.
///
/// # Errors
///
/// Returns [`DomainError`] on unsupported target, download failure, or extraction error.
pub fn install_acp_agent_with_progress<F>(
    agent: &AcpRegistryAgent,
    on_progress: F,
) -> Result<AcpResolvedCommand, DomainError>
where
    F: FnMut(AcpInstallProgress),
{
    install_acp_agent_with_progress_and_cancel(agent, None, on_progress)
}

/// Installs or updates an agent from the ACP Registry with live progress and optional cancellation.
///
/// # Errors
///
/// Returns [`DomainError`] on unsupported target, cancellation, download failure, or extraction error.
pub fn install_acp_agent_with_progress_and_cancel<F>(
    agent: &AcpRegistryAgent,
    cancel: Option<&AtomicBool>,
    mut on_progress: F,
) -> Result<AcpResolvedCommand, DomainError>
where
    F: FnMut(AcpInstallProgress),
{
    if installed_acp_version(agent).as_deref() == Some(agent.version.as_str())
        && let Some(existing) = resolve_installed_acp_command(agent)
    {
        return Ok(existing);
    }
    match agent.check_compatibility() {
        AcpCompatibility::Supported => {}
        AcpCompatibility::UnsupportedPlatform { reason } => {
            return Err(DomainError::Validation(format!(
                "{} is not compatible with this system: {reason}",
                agent.name
            )));
        }
        AcpCompatibility::MissingTool { tool } => {
            return Err(DomainError::Validation(format!(
                "{} requires `{tool}` on PATH to run",
                agent.name
            )));
        }
    }

    let target = current_target_key();
    if let Some(bin) = agent.distribution.binary.get(target) {
        let dest_dir = folio_acp_root().join(&agent.id).join(&agent.version);
        fs::create_dir_all(&dest_dir)?;

        on_progress(AcpInstallProgress {
            stage: AcpInstallStage::Connecting,
            downloaded_bytes: 0,
            total_bytes: None,
        });

        let client = reqwest::blocking::Client::builder()
            .user_agent("Folio/0.1")
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .map_err(|err| DomainError::Infrastructure(err.to_string()))?;
        let mut resp = client
            .get(&bin.archive)
            .send()
            .map_err(|err| DomainError::Infrastructure(format!("Download failed: {err}")))?;
        if !resp.status().is_success() {
            return Err(DomainError::Infrastructure(format!(
                "Download failed with HTTP {}",
                resp.status()
            )));
        }
        let total_bytes = resp.content_length();
        on_progress(AcpInstallProgress {
            stage: AcpInstallStage::Downloading,
            downloaded_bytes: 0,
            total_bytes,
        });

        let mut bytes = Vec::with_capacity(
            usize::try_from(total_bytes.unwrap_or(0)).unwrap_or(0),
        );
        let mut buf = [0u8; 32 * 1024];
        let mut downloaded_bytes: u64 = 0;
        let mut last_reported: u64 = 0;
        loop {
            if cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
                let _ = fs::remove_dir_all(&dest_dir);
                return Err(DomainError::Validation("Cancelled".to_owned()));
            }
            let read = resp
                .read(&mut buf)
                .map_err(|err| {
                    let _ = fs::remove_dir_all(&dest_dir);
                    DomainError::Infrastructure(format!("Read archive failed: {err}"))
                })?;
            if read == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..read]);
            downloaded_bytes = downloaded_bytes.saturating_add(read as u64);
            if downloaded_bytes.saturating_sub(last_reported) >= 64 * 1024 {
                last_reported = downloaded_bytes;
                on_progress(AcpInstallProgress {
                    stage: AcpInstallStage::Downloading,
                    downloaded_bytes,
                    total_bytes,
                });
            }
        }
        on_progress(AcpInstallProgress {
            stage: AcpInstallStage::Downloading,
            downloaded_bytes,
            total_bytes,
        });

        on_progress(AcpInstallProgress {
            stage: AcpInstallStage::Extracting,
            downloaded_bytes,
            total_bytes,
        });

        let rel_cmd = bin.cmd.trim_start_matches("./");
        let cmd_path = dest_dir.join(rel_cmd);
        match detect_archive_kind(&bin.archive) {
            AcpArchiveKind::RawBinary => {
                if let Some(parent) = cmd_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(&cmd_path, &bytes)?;
            }
            kind => {
                let archive_path = dest_dir.join(kind.temp_filename());
                fs::write(&archive_path, &bytes)?;
                extract_archive(&archive_path, &dest_dir, kind)?;
                let _ = fs::remove_file(&archive_path);
            }
        }
        on_progress(AcpInstallProgress {
            stage: AcpInstallStage::Verifying,
            downloaded_bytes,
            total_bytes,
        });
        if !cmd_path.is_file() {
            return Err(DomainError::Validation(format!(
                "Expected executable '{}' not found after extraction",
                cmd_path.display()
            )));
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            if let Ok(meta) = fs::metadata(&cmd_path) {
                let mut perms = meta.permissions();
                perms.set_mode(0o755);
                let _ = fs::set_permissions(&cmd_path, perms);
            }
        }

        // Prune older Folio-managed version directories after the new version succeeds.
        let agent_root = folio_acp_root().join(&agent.id);
        if let Ok(entries) = fs::read_dir(&agent_root) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() && p.file_name().and_then(|s| s.to_str()) != Some(&agent.version) {
                    let _ = fs::remove_dir_all(p);
                }
            }
        }

        return Ok(AcpResolvedCommand {
            program: cmd_path,
            args: bin.args.clone(),
            env: BTreeMap::new(),
        });
    }

    if agent.distribution.npx.is_some() || agent.distribution.uvx.is_some() {
        let dir = folio_acp_root().join(&agent.id);
        fs::create_dir_all(&dir)?;
        fs::write(dir.join(".installed"), &agent.version)?;
        if let Some(cmd) = resolve_installed_acp_command(agent) {
            return Ok(cmd);
        }
    }

    Err(DomainError::Validation(format!(
        "No compatible ACP distribution found for {} on {target}",
        agent.id
    )))
}

/// Removes a Folio-installed ACP agent directory.
///
/// # Errors
///
/// Returns [`DomainError::Infrastructure`] if removal fails.
pub fn remove_acp_agent(id: &str) -> Result<(), DomainError> {
    let dir = folio_acp_root().join(id);
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    Ok(())
}

