//! Standalone native Wayland/X11 WebKitGTK viewer subprocess for animated GitHub profile READMEs.
//!
//! Used on Linux Wayland sessions (e.g. Niri, Hyprland, Sway) where `gpui-webview` cannot embed
//! inside a native Wayland GPUI window. Spawning `folio-desktop --profile-viewer <html-path> <title>`
//! isolates the GTK event loop cleanly and preserves 100% CSS `@keyframes` and SMIL animations.

#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::path::PathBuf;
#[cfg(target_os = "linux")]
use std::process::{Command, Stdio};

/// Checks CLI arguments for `--profile-viewer <html-path> <title>`.
///
/// Returns `true` when this process ran as the standalone viewer and should exit immediately.
#[cfg(target_os = "linux")]
pub(crate) fn maybe_run_profile_viewer_from_args() -> bool {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) != Some("--profile-viewer") {
        return false;
    }
    let Some(html_path) = args.get(2).map(PathBuf::from) else {
        return true;
    };
    let title = args
        .get(3)
        .cloned()
        .unwrap_or_else(|| "GitHub Profile".to_owned());

    let html = fs::read_to_string(&html_path).unwrap_or_default();
    let _ = fs::remove_file(&html_path);

    if gtk::init().is_ok() {
        use gtk::prelude::*;
        use webkit2gtk::{WebView, WebViewExt};

        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_title(&title);
        window.set_default_size(900, 760);
        window.connect_delete_event(|_, _| {
            gtk::main_quit();
            gtk::glib::Propagation::Proceed
        });

        let webview = WebView::new();
        webview.load_html(&html, None);
        window.add(&webview);
        window.show_all();
        gtk::main();
    }
    true
}

/// Non-Linux platforms use embedded `gpui-webview` directly inside the drawer.
#[cfg(not(target_os = "linux"))]
pub(crate) fn maybe_run_profile_viewer_from_args() -> bool {
    false
}

/// Writes `html` to the Folio cache dir and launches the standalone Wayland WebKitGTK viewer.
#[cfg(target_os = "linux")]
pub(crate) fn launch_animated_profile_viewer(title: &str, html: &str) {
    let Some(cache_dir) = dirs::cache_dir().map(|base| base.join("folio").join("profile-viewer"))
    else {
        return;
    };
    if fs::create_dir_all(&cache_dir).is_err() {
        return;
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let html_path = cache_dir.join(format!("profile-{stamp}.html"));
    if fs::write(&html_path, html).is_err() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        let _ = fs::remove_file(&html_path);
        return;
    };
    let _ = Command::new(exe)
        .arg("--profile-viewer")
        .arg(&html_path)
        .arg(title)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

/// Non-Linux platforms use embedded `gpui-webview` directly inside the drawer.
#[cfg(not(target_os = "linux"))]
pub(crate) fn launch_animated_profile_viewer(_title: &str, _html: &str) {}
