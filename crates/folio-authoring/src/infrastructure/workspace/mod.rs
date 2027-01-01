//! Workspace discovery, in-memory rope buffers, and filesystem watching for Folio.

mod assets;
mod bibtex;
mod buffer;
mod diagrams;
mod error;
mod manifest;
mod platform;
mod scaffold;
mod store;
mod thumbnails;
mod watcher;

pub use assets::{
    AssetCatalogItem, compute_asset_usages, count_dir_entries, delete_asset_file,
    ensure_diagrams_dir, ensure_dir_exists, file_size_bytes, import_asset_file, read_diagram_bytes,
    read_file_bytes, read_file_text, read_workspace_doc_text, remove_dir_tree, save_diagram_asset,
    scan_diagrams_dir, scan_workspace_assets, unique_asset_dest_path, write_file_bytes,
    write_temp_diagram_preview, write_workspace_doc_text,
};
pub use bibtex::{
    BibSourceRow, append_bib_entry_to_workspace, collect_bib_source_rows,
    collect_bib_source_rows_from_docs, create_empty_bib_file, delete_bib_entry_from_workspace,
    has_bib_backup, restore_bib_backup, sync_bib_backup,
};
pub use buffer::DocumentBuffer;
pub use diagrams::{
    DiagramBundleEntry, delete_diagram_bundle, save_diagram_bundle, scan_diagram_bundles,
};
pub use error::WorkspaceError;
pub use folio_kernel;
pub use manifest::{
    ProjectOrderFileItem, build_order_item, compare_by_part_and_name,
    describe_uncommitted_order_change, find_duplicate_numbered_pair, is_orderable_doc_path,
    sync_manifest_on_create, sync_manifest_on_delete, sync_manifest_on_rename,
};
pub use platform::{
    copy_path_recursively, git_diff_uncommitted, launch_executable, open_external_url,
    read_platform_clipboard_attachments, reveal_path_in_os, save_temp_clipboard_image,
};
pub use scaffold::{
    DocumentLanguage, DualTemplate, DynamicTemplateFile, HybridTemplate, MarkdownTemplate,
    ProjectArchitecture, ProjectLayout, ProjectTemplate, ScaffoldError, ScaffoldResult,
    StylePreset, TemplateFile, TemplateRegistry, TypstTemplate, discover_style_packs,
    folio_styles_dir, generate_preset_project_files, generate_project_files,
    prepare_style_structure_in_folder, scaffold_preset_project, scaffold_project,
    scaffold_project_with_architecture, validate_project_name,
};
pub use store::{DocumentEntry, Workspace, is_image_asset_path};
pub use thumbnails::render_project_thumbnail_png;
pub use watcher::{WorkspaceEvent, WorkspaceWatcher};
