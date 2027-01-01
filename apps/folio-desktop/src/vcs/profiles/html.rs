//! Converts GitHub-flavored profile Markdown (including embedded HTML and animated SVGs)
//! into a theme-matched, self-contained HTML document for `gpui-webview`.

use pulldown_cmark::{Options, Parser, html};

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
    let ReadmeTheme {
        bg,
        fg,
        muted,
        border,
        link,
        surface,
    } = theme;

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<base href="{base_url}">
<style>
  :root {{
    color-scheme: dark light;
  }}
  * {{
    box-sizing: border-box;
  }}
  body {{
    margin: 0;
    padding: 16px 20px 32px;
    background: {bg};
    color: {fg};
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "Noto Sans", Helvetica, Arial, sans-serif;
    font-size: 14px;
    line-height: 1.6;
    word-wrap: break-word;
  }}
  a {{
    color: {link};
    text-decoration: none;
  }}
  a:hover {{
    text-decoration: underline;
  }}
  h1, h2, h3, h4, h5, h6 {{
    margin: 1.1em 0 0.5em;
    font-weight: 600;
    line-height: 1.25;
  }}
  h1 {{ font-size: 1.6em; border-bottom: 1px solid {border}; padding-bottom: 0.3em; }}
  h2 {{ font-size: 1.3em; border-bottom: 1px solid {border}; padding-bottom: 0.25em; }}
  h3 {{ font-size: 1.1em; }}
  p, ul, ol, blockquote, table, pre {{
    margin: 0 0 12px;
  }}
  img, svg, picture {{
    max-width: 100%;
    height: auto;
  }}
  hr {{
    border: 0;
    border-top: 1px solid {border};
    margin: 18px 0;
  }}
  code {{
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 85%;
    padding: 0.15em 0.4em;
    background: {surface};
    border-radius: 6px;
  }}
  pre {{
    background: {surface};
    border: 1px solid {border};
    border-radius: 8px;
    padding: 12px;
    overflow-x: auto;
  }}
  pre code {{
    background: transparent;
    padding: 0;
    font-size: 12px;
  }}
  blockquote {{
    padding: 0 12px;
    color: {muted};
    border-left: 3px solid {border};
  }}
  table {{
    border-collapse: collapse;
    width: 100%;
    display: block;
    overflow-x: auto;
  }}
  th, td {{
    border: 1px solid {border};
    padding: 6px 10px;
  }}
  th {{
    background: {surface};
    font-weight: 600;
  }}
</style>
</head>
<body>
{body_html}
</body>
</html>"#
    )
}
