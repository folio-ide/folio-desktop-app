//! Minimalist diagnostics list displaying normalized engine, diagram, and LSP issues.

use super::diagnostics::UnifiedDiagnostic;
use crate::shell::render::home::motion::section_fade_in;
use folio_kernel::{DiagnosticSource, Severity};
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::{
    App, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div, uniform_list,
};
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

mod rows;
use rows::{render_diagnostic_row, render_file_header};

/// Callback invoked when the user clicks "Send to Agent" for one or more diagnostics.
pub type DiagnosticSendCb = Rc<dyn Fn(String, &mut Window, &mut App)>;

/// Callback invoked when the user clicks a diagnostic row to jump to its source location.
pub type DiagnosticJumpCb = Rc<dyn Fn(&str, u32, u32, &mut Window, &mut App)>;

/// Callback invoked when the user toggles a file group header in the diagnostics panel.
pub type DiagnosticToggleFileCb = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Callback invoked when the user clears active filters and search query.
pub type DiagnosticClearFiltersCb = Rc<dyn Fn(&mut Window, &mut App)>;

/// Severity filter for the diagnostics panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiagnosticsFilter {
    #[default]
    All,
    Errors,
    Warnings,
}

/// Source filter for isolating compiler, Folio analyzer/diagram, or external LSP diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiagnosticsSourceFilter {
    #[default]
    All,
    Engine,
    Analyzer,
    ExternalLsp,
}

impl DiagnosticsSourceFilter {
    fn matches(self, source: DiagnosticSource) -> bool {
        match self {
            Self::All => true,
            Self::Engine => source == DiagnosticSource::Engine,
            Self::Analyzer => source == DiagnosticSource::Analyzer,
            Self::ExternalLsp => source == DiagnosticSource::ExternalLsp,
        }
    }
}

/// Summary counts computed across diagnostics in the current scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DiagnosticCounts {
    pub errors: usize,
    pub warnings: usize,
    pub total: usize,
}

/// Formats a [`DiagnosticRow`] as a concise Markdown diagnostic line.
#[must_use]
pub fn format_diagnostic_row(row: &DiagnosticRow) -> String {
    let sev = match row.severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
        Severity::Hint => "hint",
    };
    format!(
        "- [{sev}] `{}` ({}): {}",
        row.location, row.code, row.message
    )
}

/// A pre-formatted row rendered in the diagnostics panel.
#[derive(Clone)]
pub struct DiagnosticRow {
    pub id: SharedString,
    pub doc_id: SharedString,
    pub line: u32,
    pub col: u32,
    pub severity: Severity,
    pub source: DiagnosticSource,
    pub code: SharedString,
    pub message: SharedString,
    pub location: SharedString,
}

impl DiagnosticRow {
    /// Builds a display row from a normalized [`UnifiedDiagnostic`].
    #[must_use]
    pub fn from_unified(diag: &UnifiedDiagnostic) -> Self {
        Self {
            id: diag.id.clone().into(),
            doc_id: diag.doc_id.clone().into(),
            line: diag.start_line,
            col: diag.start_col,
            severity: diag.severity,
            source: diag.source,
            code: diag.code.clone().into(),
            message: diag.message.clone().into(),
            location: format!("{}:{}:{}", diag.doc_id, diag.start_line, diag.start_col).into(),
        }
    }
}

/// Virtualized display item in the grouped diagnostics list.
#[derive(Clone)]
pub enum DiagnosticDisplayItem {
    FileHeader {
        doc_id: SharedString,
        error_count: usize,
        warning_count: usize,
        collapsed: bool,
    },
    Diagnostic(DiagnosticRow),
}

/// Filters and groups diagnostic rows by file for virtualized rendering.
#[must_use]
pub fn build_diagnostic_display_items(
    rows: &[DiagnosticRow],
    filter: DiagnosticsFilter,
    source_filter: DiagnosticsSourceFilter,
    search_query: &str,
    active_doc_id: Option<&str>,
    collapsed_files: &HashSet<String>,
) -> (DiagnosticCounts, Vec<DiagnosticDisplayItem>) {
    let mut counts = DiagnosticCounts::default();
    let mut grouped: BTreeMap<&str, Vec<&DiagnosticRow>> = BTreeMap::new();
    let needle = search_query.trim().to_ascii_lowercase();

    for row in rows {
        if let Some(active) = active_doc_id
            && row.doc_id.as_ref() != active
        {
            continue;
        }
        if !source_filter.matches(row.source) {
            continue;
        }
        if !needle.is_empty()
            && !row.message.to_ascii_lowercase().contains(&needle)
            && !row.code.to_ascii_lowercase().contains(&needle)
            && !row.doc_id.to_ascii_lowercase().contains(&needle)
        {
            continue;
        }

        counts.total += 1;
        match row.severity {
            Severity::Error => counts.errors += 1,
            Severity::Warning => counts.warnings += 1,
            Severity::Info | Severity::Hint => {}
        }
        let matches_filter = match filter {
            DiagnosticsFilter::All => true,
            DiagnosticsFilter::Errors => row.severity == Severity::Error,
            DiagnosticsFilter::Warnings => row.severity == Severity::Warning,
        };
        if matches_filter {
            grouped.entry(row.doc_id.as_ref()).or_default().push(row);
        }
    }

    let mut items = Vec::new();
    for (doc_id, file_rows) in grouped {
        let mut error_count = 0;
        let mut warning_count = 0;
        for row in &file_rows {
            match row.severity {
                Severity::Error => error_count += 1,
                Severity::Warning => warning_count += 1,
                Severity::Info | Severity::Hint => {}
            }
        }
        let collapsed = collapsed_files.contains(doc_id);
        items.push(DiagnosticDisplayItem::FileHeader {
            doc_id: SharedString::from(doc_id.to_owned()),
            error_count,
            warning_count,
            collapsed,
        });
        if !collapsed {
            for row in file_rows {
                items.push(DiagnosticDisplayItem::Diagnostic(row.clone()));
            }
        }
    }

    (counts, items)
}

/// Configuration and callbacks for rendering the diagnostics list body.
pub struct DiagnosticsPanelProps {
    pub empty_label: SharedString,
    pub rows: Vec<DiagnosticRow>,
    pub filter: DiagnosticsFilter,
    pub source_filter: DiagnosticsSourceFilter,
    pub search_query: String,
    pub active_file_only: bool,
    pub active_doc_id: Option<String>,
    pub collapsed_files: HashSet<String>,
    pub on_toggle_file: DiagnosticToggleFileCb,
    pub on_clear_filters: DiagnosticClearFiltersCb,
    pub on_jump: DiagnosticJumpCb,
    pub on_send_to_agent: DiagnosticSendCb,
}

/// Renders the minimalist virtualized diagnostics list (header controls live in the dock bar).
pub fn render_diagnostics_panel(props: DiagnosticsPanelProps, cx: &App) -> impl IntoElement {
    let scope_doc = props
        .active_file_only
        .then_some(props.active_doc_id.as_deref())
        .flatten();
    let total_unfiltered = props.rows.len();
    let (_counts, items) = build_diagnostic_display_items(
        &props.rows,
        props.filter,
        props.source_filter,
        &props.search_query,
        scope_doc,
        &props.collapsed_files,
    );

    let has_active_filters = props.filter != DiagnosticsFilter::All
        || props.source_filter != DiagnosticsSourceFilter::All
        || props.active_file_only
        || !props.search_query.trim().is_empty();

    let anim_key = format!(
        "diag-list-{:?}-{:?}-{}-{}",
        props.filter,
        props.source_filter,
        props.active_file_only,
        props.search_query.trim()
    );

    let body = if items.is_empty() {
        let on_clear = Rc::clone(&props.on_clear_filters);
        let empty = if total_unfiltered > 0 && has_active_filters {
            div()
                .size_full()
                .h_flex()
                .items_center()
                .justify_center()
                .gap_2()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("No matching issues")
                .child(
                    Button::new("diagnostics-clear-filters")
                        .ghost()
                        .xsmall()
                        .label("Clear")
                        .on_click(move |_, window, cx| {
                            on_clear(window, cx);
                        }),
                )
                .into_any_element()
        } else {
            div()
                .size_full()
                .h_flex()
                .items_center()
                .justify_center()
                .gap_1p5()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(
                    Icon::new(LucideIcon::Check)
                        .xsmall()
                        .text_color(cx.theme().success.opacity(0.85)),
                )
                .child(props.empty_label)
                .into_any_element()
        };
        section_fade_in(anim_key, empty)
    } else {
        let item_count = items.len();
        let on_send = Rc::clone(&props.on_send_to_agent);
        let on_jump = Rc::clone(&props.on_jump);
        let on_toggle_file = Rc::clone(&props.on_toggle_file);

        let list = uniform_list(
            "diagnostics-virtual-list",
            item_count,
            move |range, _window, cx| {
                range
                    .map(|idx| match &items[idx] {
                        DiagnosticDisplayItem::FileHeader {
                            doc_id,
                            error_count,
                            warning_count,
                            collapsed,
                        } => render_file_header(
                            doc_id.clone(),
                            *error_count,
                            *warning_count,
                            *collapsed,
                            Rc::clone(&on_toggle_file),
                            cx,
                        )
                        .into_any_element(),
                        DiagnosticDisplayItem::Diagnostic(row) => render_diagnostic_row(
                            row.clone(),
                            Some(Rc::clone(&on_send)),
                            Rc::clone(&on_jump),
                            cx,
                        )
                        .into_any_element(),
                    })
                    .collect()
            },
        )
        .size_full();

        section_fade_in(anim_key, list)
    };

    div()
        .size_full()
        .min_h_0()
        .v_flex()
        .bg(cx.theme().background)
        .overflow_hidden()
        .pt_1()
        .child(div().flex_1().min_h_0().w_full().child(body))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(
        id: &str,
        doc_id: &str,
        severity: Severity,
        source: DiagnosticSource,
        line: u32,
        message: &str,
    ) -> DiagnosticRow {
        DiagnosticRow {
            id: SharedString::from(id.to_owned()),
            doc_id: SharedString::from(doc_id.to_owned()),
            line,
            col: 1,
            severity,
            source,
            code: SharedString::from("test"),
            message: SharedString::from(message.to_owned()),
            location: SharedString::from(format!("{doc_id}:{line}:1")),
        }
    }

    #[test]
    fn groups_by_file_counts_severities_and_respects_collapse() {
        let rows = vec![
            row("1", "b.md", Severity::Warning, DiagnosticSource::Analyzer, 5, "warn b"),
            row("2", "a.typ", Severity::Error, DiagnosticSource::Engine, 2, "err a"),
            row("3", "a.typ", Severity::Warning, DiagnosticSource::ExternalLsp, 8, "warn a"),
        ];
        let mut collapsed = HashSet::new();
        collapsed.insert("a.typ".to_owned());

        let (counts, items) = build_diagnostic_display_items(
            &rows,
            DiagnosticsFilter::All,
            DiagnosticsSourceFilter::All,
            "",
            None,
            &collapsed,
        );
        assert_eq!(
            counts,
            DiagnosticCounts {
                errors: 1,
                warnings: 2,
                total: 3,
            }
        );
        assert_eq!(items.len(), 3);
        assert!(matches!(
            &items[0],
            DiagnosticDisplayItem::FileHeader {
                doc_id,
                error_count: 1,
                warning_count: 1,
                collapsed: true,
            } if doc_id.as_ref() == "a.typ"
        ));
        assert!(matches!(
            &items[1],
            DiagnosticDisplayItem::FileHeader {
                doc_id,
                error_count: 0,
                warning_count: 1,
                collapsed: false,
            } if doc_id.as_ref() == "b.md"
        ));
        assert!(matches!(
            &items[2],
            DiagnosticDisplayItem::Diagnostic(r) if r.id.as_ref() == "1"
        ));
    }

    #[test]
    fn filters_by_severity_and_active_file() {
        let rows = vec![
            row("1", "a.typ", Severity::Error, DiagnosticSource::Engine, 2, "err a"),
            row("2", "a.typ", Severity::Warning, DiagnosticSource::Engine, 4, "warn a"),
            row("3", "b.md", Severity::Error, DiagnosticSource::Analyzer, 1, "err b"),
        ];
        let collapsed = HashSet::new();

        let (counts, items) = build_diagnostic_display_items(
            &rows,
            DiagnosticsFilter::Errors,
            DiagnosticsSourceFilter::All,
            "",
            Some("a.typ"),
            &collapsed,
        );
        assert_eq!(
            counts,
            DiagnosticCounts {
                errors: 1,
                warnings: 1,
                total: 2,
            }
        );
        assert_eq!(items.len(), 2);
        assert!(matches!(
            &items[1],
            DiagnosticDisplayItem::Diagnostic(r) if r.id.as_ref() == "1"
        ));
    }

    #[test]
    fn filters_by_source_and_search_query() {
        let rows = vec![
            row("1", "a.typ", Severity::Error, DiagnosticSource::Engine, 2, "unknown variable"),
            row("2", "a.typ", Severity::Warning, DiagnosticSource::Analyzer, 4, "diagram syntax error"),
            row("3", "b.md", Severity::Error, DiagnosticSource::ExternalLsp, 1, "unused heading"),
        ];
        let collapsed = HashSet::new();

        let (counts, items) = build_diagnostic_display_items(
            &rows,
            DiagnosticsFilter::All,
            DiagnosticsSourceFilter::Analyzer,
            "diagram",
            None,
            &collapsed,
        );
        assert_eq!(counts.total, 1);
        assert_eq!(items.len(), 2);
        assert!(matches!(
            &items[1],
            DiagnosticDisplayItem::Diagnostic(r) if r.id.as_ref() == "2"
        ));
    }
}
