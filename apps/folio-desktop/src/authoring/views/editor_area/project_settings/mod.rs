//! Project Settings: Files & Order (`Archivos y orden`) backed by `.folio/pdf.toml`.

mod order;
mod render;

pub(crate) use folio_authoring::workspace::{
    ProjectOrderFileItem, compare_by_part_and_name, describe_uncommitted_order_change,
};

/// Cohesive state for the Project Settings (`Files & Order`) view.
#[derive(Debug, Default)]
pub(crate) struct ProjectFilesState {
    pub items: Vec<ProjectOrderFileItem>,
    pub dirty: bool,
    pub highlight: Option<String>,
    pub pending_note: Option<String>,
}

impl ProjectFilesState {
    /// Clears all items and pending dirty/highlight state.
    pub(crate) fn reset(&mut self) {
        self.items.clear();
        self.dirty = false;
        self.highlight = None;
        self.pending_note = None;
    }
}
