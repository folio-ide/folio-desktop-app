use crate::authoring::views::editor_area::is_orderable_doc_path;
use folio_settings::config::PdfProjectConfig;
use std::path::Path;

pub(super) fn sync_manifest_on_create(ws_root: &Path, rel_str: &str) -> Option<(String, String)> {
    if !is_orderable_doc_path(rel_str) {
        return None;
    }
    let mut cfg = PdfProjectConfig::load_for_workspace(ws_root).unwrap_or_default();
    if cfg.files.is_empty() || cfg.files.iter().any(|f| f == rel_str) {
        return None;
    }
    let p = Path::new(rel_str);
    let folder = p
        .parent()
        .and_then(|d| d.to_str())
        .unwrap_or("")
        .to_owned();
    let file_name = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(rel_str)
        .to_owned();

    let is_manual = cfg.files.windows(2).any(|w| {
        let f0 = Path::new(&w[0]).parent().and_then(|d| d.to_str()).unwrap_or("");
        let f1 = Path::new(&w[1]).parent().and_then(|d| d.to_str()).unwrap_or("");
        f0 == f1 && w[0] > w[1]
    });

    let folder_indices: Vec<usize> = cfg
        .files
        .iter()
        .enumerate()
        .filter_map(|(i, f)| {
            let f_dir = Path::new(f).parent().and_then(|d| d.to_str()).unwrap_or("");
            (f_dir == folder).then_some(i)
        })
        .collect();

    let insert_idx = if is_manual {
        folder_indices
            .last()
            .map_or(cfg.files.len(), |&last| last + 1)
    } else if folder_indices.is_empty() {
        cfg.files.len()
    } else {
        folder_indices
            .iter()
            .copied()
            .find(|&i| cfg.files[i].as_str() > rel_str)
            .unwrap_or_else(|| folder_indices[folder_indices.len() - 1] + 1)
    };

    cfg.files.insert(insert_idx, rel_str.to_owned());
    let _ = cfg.save_for_workspace(ws_root);

    if is_manual {
        let folder_label = if folder.is_empty() {
            "root".to_owned()
        } else {
            folder
        };
        Some((file_name, folder_label))
    } else {
        None
    }
}

pub(super) fn sync_manifest_on_rename(ws_root: &Path, from_rel: &Path, to_rel: &Path, is_dir: bool) {
    let Ok(mut cfg) = PdfProjectConfig::load_for_workspace(ws_root) else {
        return;
    };
    if cfg.files.is_empty() {
        return;
    }
    let from_str = from_rel.to_string_lossy().replace('\\', "/");
    let to_str = to_rel.to_string_lossy().replace('\\', "/");
    let mut changed = false;
    for entry in &mut cfg.files {
        if is_dir {
            let prefix = format!("{from_str}/");
            if let Some(rest) = entry.strip_prefix(&prefix) {
                *entry = format!("{to_str}/{rest}");
                changed = true;
            }
        } else if *entry == from_str {
            entry.clone_from(&to_str);
            changed = true;
        }
    }
    if changed {
        let _ = cfg.save_for_workspace(ws_root);
    }
}

pub(super) fn sync_manifest_on_delete(ws_root: &Path, target: &Path, is_dir: bool) {
    let Ok(mut cfg) = PdfProjectConfig::load_for_workspace(ws_root) else {
        return;
    };
    if cfg.files.is_empty() {
        return;
    }
    let target_str = target.to_string_lossy().replace('\\', "/");
    let prev_len = cfg.files.len();
    if is_dir {
        let prefix = format!("{target_str}/");
        cfg.files.retain(|f| !f.starts_with(&prefix));
    } else {
        cfg.files.retain(|f| f != &target_str);
    }
    if cfg.files.len() != prev_len {
        let _ = cfg.save_for_workspace(ws_root);
    }
}
