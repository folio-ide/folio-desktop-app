//! Diagnostic rule verifying that `@key` citations exist in `references.bib`.

use std::collections::HashSet;
use std::path::Path;

use folio_kernel::{
    Diagnostic, DiagnosticCode, DiagnosticRule, DiagnosticSource, DocumentFormat, DocumentSnapshot,
    Severity, SourceSpan, WorkspaceFileResolver, extract_citation_hits, parse_bibtex_entries,
    suggest_similar_bib_key,
};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;

const MISSING_CITATION_ID: &str = "folio.missing_citation";

/// Diagnostic code emitted when a `@key` citation is missing from `references.bib`.
pub const CODE_MISSING_CITATION: DiagnosticCode = DiagnosticCode::from_static(MISSING_CITATION_ID);

/// Validates that every `@key` bibliographic citation exists in the workspace `references.bib`.
#[derive(Debug, Default)]
pub struct BibliographyCitationRule;

impl DiagnosticRule for BibliographyCitationRule {
    fn id(&self) -> &'static str {
        MISSING_CITATION_ID
    }

    fn applies_to(&self, format: &DocumentFormat) -> bool {
        format == &DocumentFormat::MARKDOWN || format == &DocumentFormat::TYPST
    }

    fn check(
        &self,
        document: &DocumentSnapshot,
        resolver: &dyn WorkspaceFileResolver,
    ) -> Vec<Diagnostic> {
        let is_markdown = document.format() == &DocumentFormat::MARKDOWN;
        let hits = extract_citation_hits(document.text(), is_markdown);
        if hits.is_empty() {
            return Vec::new();
        }

        let Some(bib_content) = load_workspace_bib(document.path(), resolver) else {
            return Vec::new();
        };
        let entries = parse_bibtex_entries(&bib_content);
        let keys_set: HashSet<&str> = entries.iter().map(|e| e.key.as_str()).collect();
        let candidate_keys: Vec<&str> = entries.iter().map(|e| e.key.as_str()).collect();
        let text = document.text();
        let file_label = document.id().as_str().to_owned();

        let mut diagnostics = Vec::new();
        for hit in hits {
            if keys_set.contains(hit.key.as_str()) {
                continue;
            }
            let line = text[..hit.start].bytes().filter(|&b| b == b'\n').count() + 1;
            let suggestion = suggest_similar_bib_key(&hit.key, &candidate_keys);
            let hint = if let Some(sugg) = suggestion {
                LocalizedMessage::new(keys::BIB_CITATION_MISSING_SUGGEST_DETAIL)
                    .with_arg("file", file_label.clone())
                    .with_arg("line", line as i64)
                    .with_arg("suggestion", sugg.to_owned())
            } else {
                LocalizedMessage::new(keys::BIB_CITATION_MISSING_DETAIL)
                    .with_arg("file", file_label.clone())
                    .with_arg("line", line as i64)
            };
            diagnostics.push(
                Diagnostic::new(
                    document.id().clone(),
                    SourceSpan::new(hit.start, hit.end),
                    Severity::Error,
                    DiagnosticSource::Analyzer,
                    CODE_MISSING_CITATION.clone(),
                    LocalizedMessage::new(keys::BIB_CITATION_MISSING_TITLE)
                        .with_arg("key", hit.key),
                )
                .with_hint(hint),
            );
        }
        diagnostics
    }
}

fn load_workspace_bib(doc_path: &Path, resolver: &dyn WorkspaceFileResolver) -> Option<String> {
    let candidates = [
        Path::new("references.bib").to_path_buf(),
        doc_path
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .join("references.bib"),
        doc_path
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .join("../references.bib"),
    ];
    for cand in candidates {
        if let Ok(bytes) = resolver.read_bytes(&cand)
            && let Ok(text) = String::from_utf8(bytes)
        {
            return Some(text);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use folio_kernel::{CoreError, DocumentId};

    use super::*;

    struct BibResolver(String);
    impl WorkspaceFileResolver for BibResolver {
        fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, CoreError> {
            if path.ends_with("references.bib") {
                Ok(self.0.as_bytes().to_vec())
            } else {
                Err(CoreError::Io(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "not found",
                )))
            }
        }
        fn exists(&self, path: &Path) -> bool {
            path.ends_with("references.bib")
        }
    }

    #[test]
    fn flags_missing_citation_and_suggests_similar_key() {
        let bib = "@article{rios2022,\n  author={Ríos},\n  year={2022}\n}\n";
        let md = "Según @rios2022 y también @rios2023.\n";
        let doc = DocumentSnapshot::new(
            DocumentId::new("chapters/02-marco-teorico.md"),
            PathBuf::from("chapters/02-marco-teorico.md"),
            DocumentFormat::MARKDOWN,
            1,
            md,
        );
        let diags = BibliographyCitationRule.check(&doc, &BibResolver(bib.to_owned()));
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code(), &CODE_MISSING_CITATION);
        let hint = diags[0].hint().expect("hint");
        assert_eq!(hint.key(), &keys::BIB_CITATION_MISSING_SUGGEST_DETAIL);
    }
}
