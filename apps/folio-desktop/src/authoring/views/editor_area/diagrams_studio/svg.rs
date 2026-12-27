use std::path::PathBuf;

pub(super) fn detect_diagram_dimensions(
    path: &std::path::Path,
    bytes: &[u8],
    ext: &str,
) -> Option<(f32, f32)> {
    if ext == "svg"
        && let Ok(text) = std::str::from_utf8(bytes)
        && let Some(idx) = text.find("viewBox=\"")
    {
        let rest = &text[idx + 9..];
        if let Some(end) = rest.find('"') {
            let nums: Vec<f32> = rest[..end]
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|s| !s.is_empty())
                .filter_map(|s| s.parse::<f32>().ok())
                .collect();
            if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
                return Some((nums[2], nums[3]));
            }
        }
    }
    #[expect(clippy::cast_precision_loss)]
    imagesize::size(path)
        .ok()
        .filter(|d| d.width > 0 && d.height > 0)
        .map(|d| (d.width as f32, d.height as f32))
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) fn compute_fit_zoom_pct(dims: Option<(f32, f32)>, max_w: f32, max_h: f32) -> u16 {
    let Some((w, h)) = dims.filter(|(w, h)| *w > 0.0 && *h > 0.0) else {
        return 100;
    };
    let scale = (max_w / w).min(max_h / h).clamp(0.25, 1.5);
    ((scale * 100.0).round() as u16).clamp(25, 300)
}

pub(super) fn scaled_diagram_box(dims: Option<(f32, f32)>, zoom_pct: u16) -> (f32, f32) {
    let factor = f32::from(zoom_pct.clamp(25, 300)) / 100.0;
    let (base_w, base_h) = dims
        .filter(|(w, h)| *w > 0.0 && *h > 0.0)
        .unwrap_or((680.0, 480.0));
    (
        (base_w * factor).round().max(120.0),
        (base_h * factor).round().max(80.0),
    )
}

pub(super) fn sanitize_diagram_stem(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "diagram".to_owned()
    } else {
        trimmed.to_owned()
    }
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) fn svg_to_png(svg: &str) -> Result<Vec<u8>, String> {
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    let tree = resvg::usvg::Tree::from_str(svg, &opt)
        .map_err(|e| format!("SVG parse error: {e}"))?;
    let size = tree.size();
    let scale = 2.0_f32;
    let width = (size.width() * scale).ceil().max(1.0) as u32;
    let height = (size.height() * scale).ceil().max(1.0) as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| "Failed allocating PNG pixmap".to_owned())?;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    pixmap
        .encode_png()
        .map_err(|e| format!("PNG encode error: {e}"))
}

pub(super) fn scan_diagrams_dir(ws_root: &std::path::Path) -> (bool, Vec<PathBuf>) {
    let dir = ws_root.join("assets").join("diagrams");
    if !dir.is_dir() {
        return (false, Vec::new());
    }
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return (true, Vec::new());
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|ext| {
                        matches!(
                            ext.to_ascii_lowercase().as_str(),
                            "svg" | "png" | "drawio" | "jpg" | "jpeg" | "webp"
                        )
                    })
        })
        .collect();
    files.sort();
    (true, files)
}

pub(super) fn find_drawio_executable() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            candidates.push(PathBuf::from(pf).join("draw.io").join("draw.io.exe"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            candidates.push(
                PathBuf::from(local)
                    .join("Programs")
                    .join("draw.io")
                    .join("draw.io.exe"),
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from(
            "/Applications/draw.io.app/Contents/MacOS/draw.io",
        ));
        if let Some(home) = dirs::home_dir() {
            candidates.push(home.join("Applications/draw.io.app/Contents/MacOS/draw.io"));
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        candidates.push(PathBuf::from("/usr/bin/drawio"));
        candidates.push(PathBuf::from("/opt/draw.io/drawio"));
        candidates.push(PathBuf::from("/snap/bin/drawio"));
        if let Some(home) = dirs::home_dir() {
            candidates.push(home.join(".local/bin/drawio"));
        }
    }

    if let Some(found) = candidates.into_iter().find(|p| p.is_file()) {
        return Some(found);
    }

    let path_var = std::env::var_os("PATH")?;
    let names: &[&str] = if cfg!(target_os = "windows") {
        &["draw.io.exe", "drawio.exe"]
    } else {
        &["drawio", "draw.io"]
    };
    for dir in std::env::split_paths(&path_var) {
        for name in names {
            let p = dir.join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub(super) fn open_external_url(url: &str) -> std::io::Result<()> {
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

#[cfg(test)]
mod tests {
    use super::super::DiagramKind;
    use super::*;

    #[test]
    fn renders_mermaid_svg_and_png_natively() -> Result<(), String> {
        let src = DiagramKind::Mermaid.sample_source();
        let svg = merman::Renderer::new()
            .render_svg(src)
            .map_err(|e| e.to_string())?;
        assert!(svg.svg().contains("<svg"));

        let png = svg_to_png(svg.svg())?;
        assert!(png.starts_with(b"\x89PNG"));
        Ok(())
    }

    #[test]
    fn renders_plantuml_svg_and_png_natively() -> Result<(), String> {
        let src = DiagramKind::PlantUml.sample_source();
        let svg = plantuml_core::render(src).map_err(|e| e.to_string())?;
        assert!(svg.contains("<svg"));

        let png = svg_to_png(&svg)?;
        assert!(png.starts_with(b"\x89PNG"));
        Ok(())
    }

    #[test]
    fn renders_mermaid_class_diagram_natively() -> Result<(), String> {
        let src = "classDiagram\n  direction TB\n  namespace GestionClientesYPedidos {\n    class Cliente {\n      -UUID id\n      -String nombreCompleto\n    }\n  }";
        let svg = merman::Renderer::new()
            .render_svg(src)
            .map_err(|e| e.to_string())?;
        let text = svg.svg();
        eprintln!("SVG_LEN={} HEAD={}", text.len(), &text[..text.len().min(300)]);
        assert!(text.contains("<svg"));
        Ok(())
    }
}
