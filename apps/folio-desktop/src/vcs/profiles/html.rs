//! Converts GitHub-flavored profile Markdown (including embedded HTML and animated SVGs)
//! into a theme-matched HTML document using external templates under `assets/templates/`.

use pulldown_cmark::{Options, Parser, html};

const HTML_TEMPLATE: &str = include_str!("../../../assets/templates/github_readme.html");
const CSS_TEMPLATE: &str = include_str!("../../../assets/templates/github_readme.css");

/// Theme colors injected into the embedded GitHub README stylesheet.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ReadmeTheme<'a> {
    /// Background CSS hex color.
    pub(crate) bg: &'a str,
    /// Primary foreground CSS hex color.
    pub(crate) fg: &'a str,
    /// Muted text CSS hex color.
    pub(crate) muted: &'a str,
    /// Border CSS hex color.
    pub(crate) border: &'a str,
    /// Accent / link CSS hex color.
    pub(crate) link: &'a str,
    /// Code block background CSS hex color.
    pub(crate) surface: &'a str,
}

/// Renders Markdown + inline HTML into a complete HTML page styled like GitHub.
#[must_use]
pub(crate) fn render_profile_readme_html(
    markdown: &str,
    username: &str,
    theme: ReadmeTheme<'_>,
) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_HEADING_ATTRIBUTES);

    let parser = Parser::new_ext(markdown, options);
    let mut body_html = String::with_capacity(markdown.len() + 256);
    html::push_html(&mut body_html, parser);

    let base_url = format!("https://raw.githubusercontent.com/{username}/{username}/HEAD/");
    let css = CSS_TEMPLATE
        .replace("{{bg}}", theme.bg)
        .replace("{{fg}}", theme.fg)
        .replace("{{muted}}", theme.muted)
        .replace("{{border}}", theme.border)
        .replace("{{link}}", theme.link)
        .replace("{{surface}}", theme.surface);

    HTML_TEMPLATE
        .replace("{{base_url}}", &base_url)
        .replace("{{css}}", &css)
        .replace("{{body}}", &body_html)
}
