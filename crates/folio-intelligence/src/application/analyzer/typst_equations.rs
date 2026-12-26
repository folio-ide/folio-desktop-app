//! Diagnostic validator for Typst math equations in Markdown and Typst documents.

use folio_kernel::{
    Diagnostic, DiagnosticCode, DiagnosticRule, DiagnosticSource, DocumentFormat, DocumentSnapshot,
    Severity, SourceSpan, WorkspaceFileResolver, extract_equation_spans,
    find_unrecognized_equation_command,
};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;

const TYPST_EQUATION_ERROR_ID: &str = "folio.typst_equation_error";

/// Diagnostic code emitted for unrecognized commands inside Typst math equations.
pub const CODE_TYPST_EQUATION_ERROR: DiagnosticCode =
    DiagnosticCode::from_static(TYPST_EQUATION_ERROR_ID);

/// Validates Typst equations (`$...$`, `$$...$$`, `$ ... $`) for non-Typst backslash commands
/// (e.g. `\frac`, `\comando`) with exact file and line offsets. All Typst symbols, functions, and
/// `#let` definitions are validated by the Typst compiler itself.
#[derive(Debug, Default)]
pub struct TypstEquationRule;

impl DiagnosticRule for TypstEquationRule {
    fn id(&self) -> &'static str {
        TYPST_EQUATION_ERROR_ID
    }

    fn applies_to(&self, format: &DocumentFormat) -> bool {
        format == &DocumentFormat::MARKDOWN || format == &DocumentFormat::TYPST
    }

    fn check(
        &self,
        document: &DocumentSnapshot,
        _resolver: &dyn WorkspaceFileResolver,
    ) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        let text = document.text();
        let doc_id = document.id().clone();
        let is_markdown = document.format() == &DocumentFormat::MARKDOWN;

        for span in extract_equation_spans(text, is_markdown) {
            let body = &text[span.start..span.end];
            if let Some(issue) = find_unrecognized_equation_command(body) {
                let abs_start = span.start + issue.range.start;
                let abs_end = span.start + issue.range.end;
                let diag = Diagnostic::new(
                    doc_id.clone(),
                    SourceSpan::new(abs_start, abs_end),
                    Severity::Error,
                    DiagnosticSource::Analyzer,
                    CODE_TYPST_EQUATION_ERROR.clone(),
                    LocalizedMessage::new(keys::TYPST_EQUATION_UNKNOWN_CMD_MSG)
                        .with_arg("command", issue.command.clone()),
                )
                .with_hint(
                    LocalizedMessage::new(keys::TYPST_EQUATION_UNKNOWN_CMD_DETAIL)
                        .with_arg("command", issue.command),
                );
                diagnostics.push(diag);
            }
        }

        diagnostics
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use folio_kernel::{CoreError, DocumentId};

    use super::*;

    struct DummyResolver;
    impl WorkspaceFileResolver for DummyResolver {
        fn read_bytes(&self, _path: &std::path::Path) -> Result<Vec<u8>, CoreError> {
            Err(CoreError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "not found",
            )))
        }
        fn exists(&self, _path: &std::path::Path) -> bool {
            false
        }
    }

    #[test]
    fn reports_unrecognized_command_with_exact_span_and_ignores_valid_typst_and_currency() {
        let md = "\
El costo es $100 y la suma es $sum_(i=1)^n i$.

$$ E = m c^2 $$

Aqui hay un error: $x + \\comandoDesconocido + y$.
";
        let doc = DocumentSnapshot::new(
            DocumentId::new("chapters/01-intro.md"),
            PathBuf::from("chapters/01-intro.md"),
            DocumentFormat::MARKDOWN,
            1,
            md,
        );
        let rule = TypstEquationRule;
        let diags = rule.check(&doc, &DummyResolver);
        assert_eq!(diags.len(), 1);
        let span = diags[0].span();
        assert_eq!(&md[span.start()..span.end()], "\\comandoDesconocido");
    }
}
