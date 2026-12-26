//! Diagnostic rule for remote (`http://`/`https://`) and outside-project images.

use std::path::{Component, Path};

use folio_kernel::{
    Diagnostic, DiagnosticCode, DiagnosticRule, DiagnosticSource, DocumentFormat, DocumentSnapshot,
    Severity, SourceSpan, WorkspaceFileResolver,
};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;

const REMOTE_IMAGE_ID: &str = "folio.remote_image";
const OUTSIDE_PROJECT_IMAGE_ID: &str = "folio.outside_project_image";

/// Diagnostic code emitted when a document references an internet image URL (`http://`/`https://`).
pub const CODE_REMOTE_IMAGE: DiagnosticCode = DiagnosticCode::from_static(REMOTE_IMAGE_ID);

/// Diagnostic code emitted when a document references an image outside the project root.
pub const CODE_OUTSIDE_PROJECT_IMAGE: DiagnosticCode =
    DiagnosticCode::from_static(OUTSIDE_PROJECT_IMAGE_ID);

/// Detects remote (`http://`/`https://`) and outside-project image references in Markdown and Typst.
#[derive(Debug, Default)]
pub struct ImageSourceRule;

impl DiagnosticRule for ImageSourceRule {
    fn id(&self) -> &'static str {
        REMOTE_IMAGE_ID
    }

    fn applies_to(&self, format: &DocumentFormat) -> bool {
        format == &DocumentFormat::MARKDOWN || format == &DocumentFormat::TYPST
    }

    fn check(
        &self,
        document: &DocumentSnapshot,
        _resolver: &dyn WorkspaceFileResolver,
    ) -> Vec<Diagnostic> {
        let text = document.text();
        let doc_id = document.id();
        let file_label = doc_id.as_str().to_owned();
        let refs = if document.format() == &DocumentFormat::MARKDOWN {
            scan_markdown_images(text)
        } else {
            scan_typst_images(text)
        };

        let mut diagnostics = Vec::new();
        for hit in refs {
            let line = text[..hit.span.start()].bytes().filter(|&b| b == b'\n').count() + 1;
            if is_remote_url(&hit.target) {
                diagnostics.push(
                    Diagnostic::new(
                        doc_id.clone(),
                        hit.span,
                        Severity::Error,
                        DiagnosticSource::Analyzer,
                        CODE_REMOTE_IMAGE.clone(),
                        LocalizedMessage::new(keys::IMAGE_REMOTE_TITLE),
                    )
                    .with_hint(
                        LocalizedMessage::new(keys::IMAGE_REMOTE_DETAIL)
                            .with_arg("path", hit.target)
                            .with_arg("file", file_label.clone())
                            .with_arg("line", line as i64),
                    ),
                );
            } else if is_outside_project(document.path(), &hit.target) {
                diagnostics.push(
                    Diagnostic::new(
                        doc_id.clone(),
                        hit.span,
                        Severity::Error,
                        DiagnosticSource::Analyzer,
                        CODE_OUTSIDE_PROJECT_IMAGE.clone(),
                        LocalizedMessage::new(keys::IMAGE_OUTSIDE_PROJECT_TITLE),
                    )
                    .with_hint(
                        LocalizedMessage::new(keys::IMAGE_OUTSIDE_PROJECT_DETAIL)
                            .with_arg("path", hit.target)
                            .with_arg("file", file_label.clone())
                            .with_arg("line", line as i64),
                    ),
                );
            }
        }
        diagnostics
    }
}

struct ImageHit {
    target: String,
    span: SourceSpan,
}

fn is_remote_url(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

fn is_outside_project(doc_path: &Path, target: &str) -> bool {
    let trimmed = target.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('@') {
        return false;
    }
    // Windows drive (`C:\...` or `C:/...`), UNC (`\\...`), home (`~/...`), or Unix root (`/Users/...`)
    let bytes = trimmed.as_bytes();
    if trimmed.starts_with('/')
        || trimmed.starts_with("~/")
        || trimmed.starts_with("\\\\")
        || (bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/'))
    {
        return true;
    }
    // Relative path escaping workspace root via `../`
    let base = doc_path.parent().unwrap_or_else(|| Path::new(""));
    let joined = base.join(trimmed);
    let mut depth = 0isize;
    for comp in joined.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return true;
                }
            }
            Component::Normal(_) => depth += 1,
            Component::RootDir | Component::Prefix(_) => return true,
        }
    }
    false
}

fn scan_markdown_images(source: &str) -> Vec<ImageHit> {
    let mut hits = Vec::new();
    let mut i = 0;
    let bytes = source.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'!' && bytes.get(i + 1) == Some(&b'[') {
            if let Some(close_alt) = source[i + 2..].find("](") {
                let url_start = i + 2 + close_alt + 2;
                if let Some(close_paren) = source[url_start..].find(')') {
                    let raw = source[url_start..url_start + close_paren].trim();
                    let target = raw.split_whitespace().next().unwrap_or(raw).to_owned();
                    if !target.is_empty() {
                        hits.push(ImageHit {
                            target,
                            span: SourceSpan::new(url_start, url_start + close_paren),
                        });
                    }
                    i = url_start + close_paren + 1;
                    continue;
                }
            }
        }
        i += 1;
    }
    hits
}

fn scan_typst_images(source: &str) -> Vec<ImageHit> {
    let mut hits = Vec::new();
    let mut cursor = 0;
    while let Some(rel) = source[cursor..].find("#image") {
        let start = cursor + rel;
        cursor = start + "#image".len();
        let rest = &source[cursor..];
        let ws = rest.len() - rest.trim_start().len();
        if rest[ws..].starts_with('(') {
            let after_paren = cursor + ws + 1;
            let after_ws = source[after_paren..].len() - source[after_paren..].trim_start().len();
            let q_start = after_paren + after_ws;
            if source.as_bytes().get(q_start) == Some(&b'"')
                && let Some(q_end_rel) = source[q_start + 1..].find('"')
            {
                let target = source[q_start + 1..q_start + 1 + q_end_rel].to_owned();
                hits.push(ImageHit {
                    target,
                    span: SourceSpan::new(q_start + 1, q_start + 1 + q_end_rel),
                });
                cursor = q_start + 1 + q_end_rel + 1;
            }
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use folio_kernel::{CoreError, DocumentId};

    use super::*;

    struct DummyResolver;
    impl WorkspaceFileResolver for DummyResolver {
        fn read_bytes(&self, _path: &Path) -> Result<Vec<u8>, CoreError> {
            Err(CoreError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "not found",
            )))
        }
        fn exists(&self, _path: &Path) -> bool {
            false
        }
    }

    #[test]
    fn detects_remote_and_outside_project_images() {
        let md = "\
![Plano](https://example.org/plano.png)
![Sur](/home/user/Descargas/sur.jpg)
![Local](assets/ok.png)
";
        let doc = DocumentSnapshot::new(
            DocumentId::new("chapters/03-metodologia.md"),
            PathBuf::from("chapters/03-metodologia.md"),
            DocumentFormat::MARKDOWN,
            1,
            md,
        );
        let diags = ImageSourceRule.check(&doc, &DummyResolver);
        assert_eq!(diags.len(), 2);
        assert_eq!(diags[0].code(), &CODE_REMOTE_IMAGE);
        assert_eq!(diags[1].code(), &CODE_OUTSIDE_PROJECT_IMAGE);
    }
}
