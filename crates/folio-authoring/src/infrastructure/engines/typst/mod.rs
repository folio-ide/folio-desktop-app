//! External CLI Typst document engine and bundle/style helpers implementing `DocumentEngine`.

mod bundle;
mod cli_engine;
mod fonts;
mod style;

pub use crate::infrastructure::engines::pdf_rasterizer::{
    PdfOutlineItem, PdfPageTextLayer, PdfTextWord,
};
pub use bundle::{
    BundleInputFile, BundleItem, CalloutStyle, CompiledPdfBundle, CompiledPdfDocument,
    DocxExportReport, HeadingStyle, MarginPreset, PageOrientation, PaperSize, PdfBundleConfig,
    TextDiagramKind, collect_bundle_diagram_failures, collect_diagram_diagnostics,
    compile_bundle_document, compile_bundle_items, compile_bundle_preview,
    compile_snapshot_to_pdf_document, compose_bundle_typst, export_bundle_items_docx,
    export_bundle_items_pdf, export_bundle_pdf, isolate_standalone_image_lines, markdown_to_typst,
    pandoc_markdown_to_typst, parse_diagram_attrs_and_body, render_text_diagram_svg,
};
pub use cli_engine::{TypstCliEngine, missing_engine_error};
pub use folio_kernel;
pub use fonts::available_font_families;
pub use style::{
    ParsedEntryTyp, StyleArgKind, StyleAstModel, StyleBlockDef, StyleCapabilities, StyleColorToken,
    StyleSetArg, StyleSetRule, StyleValueToken, apply_design_slot_in_style, apply_span_overrides,
    discover_entry_typ, discover_style_template, enable_folio_theme_in_style_typ,
    inspect_style_typ, parse_active_design_libraries, parse_entry_typ, parse_style_ast,
    parse_style_typ, prune_missing_preset_imports, toggle_design_library_in_style,
    update_entry_typ, update_style_typ, wrap_chapter_with_style,
};
