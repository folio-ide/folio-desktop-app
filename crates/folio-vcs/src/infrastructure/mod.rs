//! Infrastructure layer for Version Control (`folio-vcs`): Git CLI adapter.

mod git;

pub use git::{
    CloneError, CloneErrorKind, CloneProgress, GitCliProvider, classify_clone_error,
    clone_repository_with_progress, infer_repo_name, is_folio_project, parse_clone_progress,
    suggest_free_dir,
};
