//! Charts Studio domain specification, per-chart theme palettes, SVG/PNG rendering,
//! and minidirectory persistence (`assets/charts/<name>/`).

pub mod model;
pub mod storage;
pub mod svg_export;

pub use model::{
    ChartCandle, ChartKind, ChartOutputFormat, ChartPalette, ChartSankeyLink, ChartSeries,
    ChartSpec, ChartThemePreset,
};
pub use storage::{ChartBundleEntry, delete_chart_bundle, save_chart_bundle, scan_chart_bundles};
pub use svg_export::{render_chart_png, render_chart_svg};
