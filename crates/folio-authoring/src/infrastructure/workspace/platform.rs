//! Cross-platform OS and filesystem helpers shared across Folio infrastructure.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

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

/// Returns uncommitted `git diff` output for `ws_root` when available.
#[must_use]
pub fn git_diff_uncommitted(ws_root: &Path) -> Option<String> {
    let out = std::process::Command::new("git")
        .arg("diff")
        .current_dir(ws_root)
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Saves pasted clipboard image bytes into a temporary file and returns its path.
#[must_use]
pub fn save_temp_clipboard_image(bytes: &[u8], ext: &str, idx: usize) -> Option<PathBuf> {
    let path = std::env::temp_dir().join(format!("folio-paste-{}-{idx}.{ext}", epoch_secs()));
    std::fs::write(&path, bytes).ok().map(|()| path)
}

/// Reads image or file attachments from the host platform clipboard when GPUI does not expose them directly.
#[cfg(target_os = "linux")]
#[must_use]
pub fn read_platform_clipboard_attachments() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let types_out = std::process::Command::new("wl-paste")
        .arg("--list-types")
        .output();
    if let Ok(list) = types_out
        && list.status.success()
    {
        let types = String::from_utf8_lossy(&list.stdout);
        for (mime, ext) in [
            ("image/png", "png"),
            ("image/jpeg", "jpg"),
            ("image/webp", "webp"),
            ("image/gif", "gif"),
        ] {
            if types.lines().any(|l| l.trim() == mime)
                && let Ok(img) = std::process::Command::new("wl-paste")
                    .args(["--no-newline", "--type", mime])
                    .output()
                && img.status.success()
                && !img.stdout.is_empty()
            {
                let path =
                    std::env::temp_dir().join(format!("folio-paste-{}.{ext}", epoch_secs()));
                if std::fs::write(&path, &img.stdout).is_ok() {
                    out.push(path);
                    return out;
                }
            }
        }
        if types.lines().any(|l| l.trim() == "text/uri-list")
            && let Ok(uris) = std::process::Command::new("wl-paste")
                .args(["--no-newline", "--type", "text/uri-list"])
                .output()
            && uris.status.success()
        {
            for line in String::from_utf8_lossy(&uris.stdout).lines() {
                if let Some(raw_path) = line.trim().strip_prefix("file://") {
                    let path = PathBuf::from(raw_path);
                    if path.is_file() {
                        out.push(path);
                    }
                }
            }
            if !out.is_empty() {
                return out;
            }
        }
    }
    for (mime, ext) in [("image/png", "png"), ("image/jpeg", "jpg")] {
        if let Ok(img) = std::process::Command::new("xclip")
            .args(["-selection", "clipboard", "-t", mime, "-o"])
            .output()
            && img.status.success()
            && !img.stdout.is_empty()
        {
            let path = std::env::temp_dir().join(format!("folio-paste-{}.{ext}", epoch_secs()));
            if std::fs::write(&path, &img.stdout).is_ok() {
                out.push(path);
                return out;
            }
        }
    }
    out
}

/// Reads image or file attachments from the host platform clipboard when GPUI does not expose them directly.
#[cfg(target_os = "windows")]
#[must_use]
pub fn read_platform_clipboard_attachments() -> Vec<PathBuf> {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let mut out = Vec::new();
    let img_path = std::env::temp_dir().join(format!("folio-paste-{}.png", epoch_secs()));
    let escaped_img = img_path.to_string_lossy().replace('\'', "''");
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; \
         if ([System.Windows.Forms.Clipboard]::ContainsImage()) {{ \
           $img = [System.Windows.Forms.Clipboard]::GetImage(); \
           $img.Save('{escaped_img}', [System.Drawing.Imaging.ImageFormat]::Png); \
           Write-Output 'IMAGE'; \
         }} elseif ([System.Windows.Forms.Clipboard]::ContainsFileDropList()) {{ \
           foreach ($f in [System.Windows.Forms.Clipboard]::GetFileDropList()) {{ Write-Output $f }} \
         }}"
    );
    if let Ok(output) = std::process::Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        && output.status.success()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if line == "IMAGE" && img_path.is_file() {
                out.push(img_path);
                return out;
            }
            let p = PathBuf::from(line);
            if p.is_file() {
                out.push(p);
            }
        }
    }
    out
}

/// Reads image or file attachments from the host platform clipboard when GPUI does not expose them directly.
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
#[must_use]
pub fn read_platform_clipboard_attachments() -> Vec<PathBuf> {
    Vec::new()
}
