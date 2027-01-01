//! Project Settings: Files & Order (`Archivos y orden`) backed by `.folio/pdf.toml`.

mod order;
mod render;

pub(crate) use folio_authoring::workspace::{
    ProjectOrderFileItem, compare_by_part_and_name, describe_uncommitted_order_change,
};

/// Cohesive state for the Project Settings (`Files & Order`) view.
/// Cached counts shown in the IDE document sidebar (updated asynchronously off the UI thread).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IdeProjectCounts {
    pub bib_entries: usize,
    pub assets: usize,
    pub diagrams: usize,
    pub charts: usize,
}

#[derive(Debug, Default)]
pub(crate) struct ProjectFilesState {
    pub items: Vec<ProjectOrderFileItem>,
    pub dirty: bool,
    pub highlight: Option<String>,
    pub pending_note: Option<String>,
    pub sidebar_counts: IdeProjectCounts,
    pub sidebar_counts_gen: u64,
}

impl ProjectFilesState {
    /// Clears all items and pending dirty/highlight state.
    pub(crate) fn reset(&mut self) {
        self.items.clear();
        self.dirty = false;
        self.highlight = None;
        self.pending_note = None;
        self.sidebar_counts = IdeProjectCounts::default();
        self.sidebar_counts_gen = self.sidebar_counts_gen.wrapping_add(1);
    }
}
