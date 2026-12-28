use std::path::PathBuf;

/// Active view shown inside the left sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SidebarMode {
    Explorer,
    Search,
    SourceControl,
}

/// Active inline prompt state inside the workspace explorer.
#[derive(Debug, Clone)]
pub(crate) enum ExplorerPromptKind {
    NewFile { parent_dir: PathBuf },
    NewFolder { parent_dir: PathBuf },
    Rename { target: PathBuf, is_dir: bool },
}

/// Active top-level section inside the Home view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum HomeSection {
    #[default]
    Compose,
    Projects,
    NewProject,
    ConvertFolder,
    DocumentProposal,
    Styles,
    Agents,
}
