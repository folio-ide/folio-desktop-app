use std::path::Path;
use std::process::Command;
use folio_kernel::DomainError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::infrastructure::acp_registry) enum AcpArchiveKind {
    Zip,
    TarGz,
    TarBz2,
    TarXz,
    RawBinary,
}

impl AcpArchiveKind {
    pub(super) const fn temp_filename(self) -> &'static str {
        match self {
            Self::Zip => "archive.zip",
            Self::TarGz => "archive.tar.gz",
            Self::TarBz2 => "archive.tar.bz2",
            Self::TarXz => "archive.tar.xz",
            Self::RawBinary => "binary",
        }
    }
}

pub(in crate::infrastructure::acp_registry) fn detect_archive_kind(url: &str) -> AcpArchiveKind {
    let clean = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .to_ascii_lowercase();
    let ext = Path::new(&clean).extension().and_then(|e| e.to_str());
    if ext.is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        AcpArchiveKind::Zip
    } else if clean.ends_with(".tar.gz") || ext.is_some_and(|e| e.eq_ignore_ascii_case("tgz")) {
        AcpArchiveKind::TarGz
    } else if clean.ends_with(".tar.bz2") || ext.is_some_and(|e| e.eq_ignore_ascii_case("tbz2")) {
        AcpArchiveKind::TarBz2
    } else if clean.ends_with(".tar.xz") || ext.is_some_and(|e| e.eq_ignore_ascii_case("txz")) {
        AcpArchiveKind::TarXz
    } else {
        AcpArchiveKind::RawBinary
    }
}

fn run_hidden(mut cmd: Command) -> std::io::Result<std::process::ExitStatus> {
    crate::hide_windows_console(&mut cmd);
    cmd.status()
}

pub(super) fn extract_archive(
    archive_path: &Path,
    dest_dir: &Path,
    kind: AcpArchiveKind,
) -> Result<(), DomainError> {
    let status = match kind {
        AcpArchiveKind::Zip => {
            #[cfg(target_os = "windows")]
            {
                let mut cmd = Command::new("tar");
                cmd.arg("-xf").arg(archive_path).arg("-C").arg(dest_dir);
                run_hidden(cmd)?
            }
            #[cfg(not(target_os = "windows"))]
            {
                let mut unzip = Command::new("unzip");
                unzip.arg("-o").arg(archive_path).arg("-d").arg(dest_dir);
                if let Ok(s) = run_hidden(unzip) {
                    s
                } else {
                    let mut tar = Command::new("tar");
                    tar.arg("-xf").arg(archive_path).arg("-C").arg(dest_dir);
                    run_hidden(tar)?
                }
            }
        }
        AcpArchiveKind::TarGz => {
            let mut cmd = Command::new("tar");
            cmd.arg("-xzf").arg(archive_path).arg("-C").arg(dest_dir);
            run_hidden(cmd)?
        }
        AcpArchiveKind::TarBz2 => {
            let mut cmd = Command::new("tar");
            cmd.arg("-xjf").arg(archive_path).arg("-C").arg(dest_dir);
            run_hidden(cmd)?
        }
        AcpArchiveKind::TarXz => {
            let mut cmd = Command::new("tar");
            cmd.arg("-xJf").arg(archive_path).arg("-C").arg(dest_dir);
            run_hidden(cmd)?
        }
        AcpArchiveKind::RawBinary => return Ok(()),
    };
    if !status.success() {
        return Err(DomainError::Validation(format!(
            "Failed to extract archive {}",
            archive_path.display()
        )));
    }
    Ok(())
}

