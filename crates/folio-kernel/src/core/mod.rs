//! Engine-agnostic domain models, diagnostics, and contracts for Folio.
//!
//! Concrete document engines (such as Typst, Markdown, or `AsciiDoc`), the
//! unified analyzer, the desktop UI, and future CLI tools all communicate
//! through the types and traits defined in this crate.

mod analyzer;
mod bibliography;
mod diagnostic;
mod document;
mod engine;
mod error;
mod typst_equations;

pub use crate::i18n as folio_i18n;
pub use analyzer::{Analyzer, DiagnosticRule};
pub use bibliography::{
    BibEntry, BibEntryMetadata, BibMergePlan, CitationHit, append_bibtex_entries,
    extract_bib_metadata, extract_citation_hits, parse_bibtex_entries, parse_citation_key_at,
    plan_bibtex_merge, remove_bibtex_entry, suggest_similar_bib_key,
};
pub use diagnostic::{Diagnostic, DiagnosticCode, DiagnosticSource, Severity};
pub use document::{
    DocumentFormat, DocumentId, DocumentSnapshot, OutlineItem, SourcePosition, SourceSpan,
};
pub use engine::{
    CompiledDocument, DocumentEngine, EngineCapabilities, EngineId, ExportFormat, PreviewPage,
    RenderedContent, WorkspaceFileResolver,
};
pub use error::CoreError;
pub use typst_equations::{
    EquationCommandIssue, EquationSpan, extract_equation_spans, find_unrecognized_equation_command,
    try_parse_inline_math,
};
