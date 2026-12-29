//! Chart domain specification, theme palettes, and JSON serialization.

use serde::{Deserialize, Serialize};

/// Supported chart types matching `gpui_kit::component::chart` and `gpui_kit::component::plot::shape`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChartKind {
    /// Filled area chart.
    Area,
    /// Circular arc / gauge chart (`plot::shape::Arc`).
    ArcGauge,
    /// Vertical or horizontal bar chart.
    #[default]
    Bar,
    /// Financial OHLC candlestick chart.
    Candlestick,
    /// Line chart with optional smoothing.
    Line,
    /// Circular pie or donut chart.
    Pie,
    /// Multi-axis spider/radar chart.
    Radar,
    /// Polar radial line chart (`plot::shape::RadialLine`).
    RadialLine,
    /// Flow diagram between weighted nodes.
    Sankey,
}

impl ChartKind {
    /// All supported chart kinds in display order.
    pub const ALL: [Self; 9] = [
        Self::Bar,
        Self::Line,
        Self::Area,
        Self::Pie,
        Self::Radar,
        Self::RadialLine,
        Self::ArcGauge,
        Self::Candlestick,
        Self::Sankey,
    ];

    /// Stable machine identifier.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Area => "area",
            Self::ArcGauge => "arc_gauge",
            Self::Bar => "bar",
            Self::Candlestick => "candlestick",
            Self::Line => "line",
            Self::Pie => "pie",
            Self::Radar => "radar",
            Self::RadialLine => "radial_line",
            Self::Sankey => "sankey",
        }
    }

    /// Human-readable short label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Area => "Area",
            Self::ArcGauge => "Arc / Gauge",
            Self::Bar => "Bar",
            Self::Candlestick => "Candlestick",
            Self::Line => "Line",
            Self::Pie => "Pie",
            Self::Radar => "Radar",
            Self::RadialLine => "Radial Line",
            Self::Sankey => "Sankey",
        }
    }
}

/// Export file formats for rendered charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChartOutputFormat {
    /// Scalable vector graphics.
    #[default]
    Svg,
    /// Raster PNG at configured width/height/scale.
    Png,
}

impl ChartOutputFormat {
    /// File extension slug (`"svg"` or `"png"`).
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Png => "png",
        }
    }

    /// Display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Svg => "SVG",
            Self::Png => "PNG",
        }
    }
}

/// Independent per-chart visual theme presets (defaults to `AppTheme`, adapting to the IDE theme).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChartThemePreset {
    /// Adapts dynamically to the active Folio application theme.
    #[default]
    AppTheme,
    /// Clean light background suitable for academic papers and printed PDFs.
    LightPublication,
    /// High-contrast dark studio palette.
    DarkStudio,
    /// Monochrome / grayscale palette for print-ready journals.
    AcademicGrayscale,
    /// Okabe-Ito colorblind-safe categorical palette.
    ColorblindSafe,
    /// Soft pastel categorical palette.
    Pastel,
}

impl ChartThemePreset {
    /// All built-in chart theme presets.
    pub const ALL: [Self; 6] = [
        Self::AppTheme,
        Self::LightPublication,
        Self::DarkStudio,
        Self::AcademicGrayscale,
        Self::ColorblindSafe,
        Self::Pastel,
    ];

    /// Display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AppTheme => "App Theme",
            Self::LightPublication => "Light",
            Self::DarkStudio => "Dark",
            Self::AcademicGrayscale => "Academic",
            Self::ColorblindSafe => "Colorblind",
            Self::Pastel => "Pastel",
        }
    }

    /// Resolves the concrete color palette for this theme preset.
    #[must_use]
    pub fn palette(self) -> ChartPalette {
        match self {
            Self::AppTheme | Self::LightPublication => ChartPalette {
                background: "#FFFFFF".to_owned(),
                foreground: "#111827".to_owned(),
                muted: "#6B7280".to_owned(),
                grid: "#E5E7EB".to_owned(),
                axis: "#9CA3AF".to_owned(),
                series: vec![
                    "#2563EB".to_owned(),
                    "#059669".to_owned(),
                    "#D97706".to_owned(),
                    "#DC2626".to_owned(),
                    "#7C3AED".to_owned(),
                    "#0891B2".to_owned(),
                ],
                bullish: "#16A34A".to_owned(),
                bearish: "#DC2626".to_owned(),
            },
            Self::DarkStudio => ChartPalette {
                background: "#0F172A".to_owned(),
                foreground: "#F8FAFC".to_owned(),
                muted: "#94A3B8".to_owned(),
                grid: "#1E293B".to_owned(),
                axis: "#475569".to_owned(),
                series: vec![
                    "#38BDF8".to_owned(),
                    "#34D399".to_owned(),
                    "#FBBF24".to_owned(),
                    "#FB7185".to_owned(),
                    "#A78BFA".to_owned(),
                    "#2DD4BF".to_owned(),
                ],
                bullish: "#22C55E".to_owned(),
                bearish: "#F43F5E".to_owned(),
            },
            Self::AcademicGrayscale => ChartPalette {
                background: "#FFFFFF".to_owned(),
                foreground: "#111111".to_owned(),
                muted: "#525252".to_owned(),
                grid: "#E5E5E5".to_owned(),
                axis: "#737373".to_owned(),
                series: vec![
                    "#171717".to_owned(),
                    "#525252".to_owned(),
                    "#737373".to_owned(),
                    "#A3A3A3".to_owned(),
                    "#D4D4D4".to_owned(),
                ],
                bullish: "#262626".to_owned(),
                bearish: "#A3A3A3".to_owned(),
            },
            Self::ColorblindSafe => ChartPalette {
                background: "#FFFFFF".to_owned(),
                foreground: "#1F2937".to_owned(),
                muted: "#4B5563".to_owned(),
                grid: "#E5E7EB".to_owned(),
                axis: "#9CA3AF".to_owned(),
                series: vec![
                    "#0072B2".to_owned(),
                    "#E69F00".to_owned(),
                    "#009E73".to_owned(),
                    "#CC79A7".to_owned(),
                    "#56B4E9".to_owned(),
                    "#D55E00".to_owned(),
                ],
                bullish: "#009E73".to_owned(),
                bearish: "#D55E00".to_owned(),
            },
            Self::Pastel => ChartPalette {
                background: "#FFFDF9".to_owned(),
                foreground: "#292524".to_owned(),
                muted: "#78716C".to_owned(),
                grid: "#F3EFEA".to_owned(),
                axis: "#D6D3D1".to_owned(),
                series: vec![
                    "#93C5FD".to_owned(),
                    "#86EFAC".to_owned(),
                    "#FDE68A".to_owned(),
                    "#FCA5A5".to_owned(),
                    "#C4B5FD".to_owned(),
                    "#FDBA74".to_owned(),
                ],
                bullish: "#4ADE80".to_owned(),
                bearish: "#FB7185".to_owned(),
            },
        }
    }
}

/// Concrete hex color palette applied to an individual chart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChartPalette {
    /// Canvas background hex (`#RRGGBB`).
    pub background: String,
    /// Primary title and label hex.
    pub foreground: String,
    /// Subtitle and axis tick text hex.
    pub muted: String,
    /// Gridline hex.
    pub grid: String,
    /// Axis baseline hex.
    pub axis: String,
    /// Ordered categorical/series colors (`#RRGGBB`).
    pub series: Vec<String>,
    /// Bullish candle color (`Candlestick`).
    pub bullish: String,
    /// Bearish candle color (`Candlestick`).
    pub bearish: String,
}

/// A named numeric data series aligned with `categories`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartSeries {
    /// Series display name shown in legends and tooltips.
    pub name: String,
    /// Numeric values aligned with `ChartSpec::categories`.
    pub values: Vec<f64>,
}

/// A single OHLC candle for [`ChartKind::Candlestick`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartCandle {
    /// X-axis label (e.g. date or period).
    pub label: String,
    /// Opening value.
    pub open: f64,
    /// Highest value.
    pub high: f64,
    /// Lowest value.
    pub low: f64,
    /// Closing value.
    pub close: f64,
}

/// A weighted flow link between two named nodes for [`ChartKind::Sankey`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartSankeyLink {
    /// Source node name.
    pub source: String,
    /// Target node name.
    pub target: String,
    /// Flow magnitude.
    pub value: f64,
}

/// Complete editable specification for a chart in Charts Studio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[expect(clippy::struct_excessive_bools)]
pub struct ChartSpec {
    /// Active chart type.
    pub kind: ChartKind,
    /// Main chart heading.
    pub title: String,
    /// Optional subtitle shown below `title`.
    pub subtitle: String,
    /// X-axis label.
    pub x_label: String,
    /// Y-axis label.
    pub y_label: String,
    /// Target export/preview width in logical pixels.
    pub width_px: u32,
    /// Target export/preview height in logical pixels.
    pub height_px: u32,
    /// Render gridlines behind series.
    pub show_grid: bool,
    /// Render legend.
    pub show_legend: bool,
    /// Render numeric value labels on bars/points/slices.
    pub show_values: bool,
    /// Use smooth Bezier curves on `Line` / `Area`.
    pub smooth: bool,
    /// Use step-after interpolation on `Line` / `Area`.
    #[serde(default)]
    pub step: bool,
    /// Stack multiple series on `Bar` / `Area`.
    pub stacked: bool,
    /// Render horizontal bars on `Bar`.
    pub horizontal: bool,
    /// Render inner hole (donut) on `Pie`.
    pub donut: bool,
    /// Slice spacing angle in radians on `Pie` / `Donut`.
    #[serde(default)]
    pub pad_angle: f32,
    /// Transparent canvas background on export/preview.
    pub transparent_bg: bool,
    /// Line/area stroke thickness in px.
    pub stroke_width: f32,
    /// Fill opacity (`0.05..=1.0`) for `Area` / `Radar` / `Bar`.
    pub fill_opacity: f32,
    /// Corner radius for `Bar` in px.
    pub bar_radius: f32,
    /// Per-chart theme preset.
    pub theme: ChartThemePreset,
    /// Optional custom palette overriding `theme.palette()`.
    pub custom_palette: Option<ChartPalette>,
    /// Shared X-axis categories / radar axes / pie slice names.
    pub categories: Vec<String>,
    /// Series data used by `Bar`, `Line`, `Area`, `Pie`, `Radar`.
    pub series: Vec<ChartSeries>,
    /// OHLC data used by `Candlestick`.
    pub candles: Vec<ChartCandle>,
    /// Flow links used by `Sankey`.
    pub sankey_links: Vec<ChartSankeyLink>,
}

impl ChartSpec {
    /// Returns the active color palette (custom override if set, otherwise preset).
    #[must_use]
    pub fn effective_palette(&self) -> ChartPalette {
        self.custom_palette
            .clone()
            .unwrap_or_else(|| self.theme.palette())
    }

    /// Creates a rich starter specification for `kind`.
    #[must_use]
    pub fn sample(kind: ChartKind) -> Self {
        Self {
            kind,
            title: format!("{} Chart", kind.label()),
            subtitle: "Sample dataset".to_owned(),
            x_label: "Period".to_owned(),
            y_label: "Value".to_owned(),
            width_px: 760,
            height_px: 440,
            show_grid: true,
            show_legend: true,
            show_values: false,
            smooth: true,
            step: false,
            stacked: false,
            horizontal: false,
            donut: false,
            pad_angle: 0.0,
            transparent_bg: false,
            stroke_width: 2.5,
            fill_opacity: 0.35,
            bar_radius: 4.0,
            theme: ChartThemePreset::AppTheme,
            custom_palette: None,
            categories: vec![
                "Q1".to_owned(),
                "Q2".to_owned(),
                "Q3".to_owned(),
                "Q4".to_owned(),
                "Q5".to_owned(),
            ],
            series: vec![
                ChartSeries {
                    name: "Series A".to_owned(),
                    values: vec![42.0, 58.0, 71.0, 64.0, 89.0],
                },
                ChartSeries {
                    name: "Series B".to_owned(),
                    values: vec![28.0, 44.0, 52.0, 68.0, 74.0],
                },
            ],
            candles: vec![
                ChartCandle { label: "Mon".into(), open: 102.0, high: 112.0, low: 98.0, close: 109.0 },
                ChartCandle { label: "Tue".into(), open: 109.0, high: 115.0, low: 104.0, close: 106.0 },
                ChartCandle { label: "Wed".into(), open: 106.0, high: 118.0, low: 105.0, close: 116.0 },
                ChartCandle { label: "Thu".into(), open: 116.0, high: 121.0, low: 110.0, close: 113.0 },
                ChartCandle { label: "Fri".into(), open: 113.0, high: 126.0, low: 112.0, close: 124.0 },
            ],
            sankey_links: vec![
                ChartSankeyLink { source: "Input".into(), target: "Process A".into(), value: 45.0 },
                ChartSankeyLink { source: "Input".into(), target: "Process B".into(), value: 30.0 },
                ChartSankeyLink { source: "Process A".into(), target: "Output".into(), value: 35.0 },
                ChartSankeyLink { source: "Process A".into(), target: "Loss".into(), value: 10.0 },
                ChartSankeyLink { source: "Process B".into(), target: "Output".into(), value: 25.0 },
                ChartSankeyLink { source: "Process B".into(), target: "Loss".into(), value: 5.0 },
            ],
        }
    }

    /// Serializes this spec to pretty-printed JSON.
    ///
    /// # Errors
    ///
    /// Returns an error if serialization fails.
    pub fn to_pretty_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| format!("Failed serializing chart: {e}"))
    }

    /// Parses a [`ChartSpec`] from JSON.
    ///
    /// # Errors
    ///
    /// Returns an error if the JSON is invalid.
    pub fn from_json(raw: &str) -> Result<Self, String> {
        serde_json::from_str(raw).map_err(|e| format!("Invalid chart JSON: {e}"))
    }
}

impl Default for ChartSpec {
    fn default() -> Self {
        Self::sample(ChartKind::Bar)
    }
}
