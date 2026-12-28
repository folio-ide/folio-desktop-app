//! Cross-platform OS and filesystem helpers shared across Folio infrastructure.

use std::path::Path;

/// Opens a file or folder in the host operating system's native file manager.
pub fn reveal_path_in_os(path: &Path) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(path).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(path).spawn();
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
}

/// Opens an external HTTP/HTTPS URL in the user's default browser.
///
/// # Errors
///
/// Returns an [`std::io::Error`] if launching the OS URL handler fails.
pub fn open_external_url(url: &str) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(url).spawn()?;
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(url).spawn()?;
    }
    Ok(())
}

/// Launches an external executable with an optional target file and working directory.
///
/// # Errors
///
/// Returns an [`std::io::Error`] if spawning the process fails.
pub fn launch_executable(
    bin: &Path,
    target_file: Option<&Path>,
    working_dir: Option<&Path>,
) -> std::io::Result<()> {
    let mut cmd = std::process::Command::new(bin);
    if let Some(file) = target_file {
        cmd.arg(file);
    } else if let Some(dir) = working_dir.filter(|d| d.is_dir()) {
        cmd.current_dir(dir);
    }
    cmd.spawn().map(|_| ())
}

/// Recursively copies a file or directory tree from `src` to `dst`.
///
/// # Errors
///
/// Returns an [`std::io::Error`] if any directory creation or file copy fails.
pub fn copy_path_recursively(src: &Path, dst: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        std::fs::create_dir_all(dst)?;
        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            copy_path_recursively(&entry.path(), &dst.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(src, dst)?;
        Ok(())
    }
}
