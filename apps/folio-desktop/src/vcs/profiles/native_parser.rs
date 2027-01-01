//! Lightweight native parser for GitHub profile READMEs when `gpui-webview` is unavailable
//! (e.g. native Wayland sessions on Linux such as Niri, Hyprland, or Sway).
//!
//! Handles `<picture>` dark/light source selection, `<img src width alt>`, `<a href>`,
//! `<div align="center">`, headings, paragraphs, rules, and Markdown `![alt](url)` images.

/// A single image element parsed from a GitHub profile README.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ProfileImage {
    /// Absolute URL (relative paths resolved against `raw.githubusercontent.com/<user>/<user>/HEAD/`).
    pub(crate) url: String,
    /// Alt text shown if the image fails to load or is still fetching.
    pub(crate) alt: String,
    /// Optional wrapping hyperlink (`<a href="...">`).
    pub(crate) link: Option<String>,
    /// Optional width percentage parsed from `width="49%"` (in `0.0..=1.0`).
    pub(crate) width_fraction: Option<f32>,
}

/// High-level render block for native GPUI profile display.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ProfileBlock {
    /// Horizontal row of images/badges (centered when inside `<div align="center">`).
    ImageRow {
        /// Whether this row should be centered horizontally.
        centered: bool,
        /// Images appearing in this row.
        images: Vec<ProfileImage>,
    },
    /// Markdown heading (`#`, `##`, `###`, ...).
    Heading {
        /// Heading level (1–6).
        level: u8,
        /// Plain heading text.
        text: String,
    },
    /// Plain paragraph text.
    Paragraph {
        /// Whether the paragraph should be centered.
        centered: bool,
        /// Plain text content.
        text: String,
    },
    /// Horizontal divider (`---` or `<hr>`).
    Rule,
}

fn resolve_url(raw: &str, base_url: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("mailto:")
    {
        return trimmed.to_owned();
    }
    let clean = trimmed.trim_start_matches("./").trim_start_matches('/');
    format!("{base_url}{clean}")
}

fn extract_attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let needle = format!("{name}=");
    let mut search_from = 0;
    while let Some(pos) = lower[search_from..].find(&needle) {
        let abs = search_from + pos;
        let prev = lower[..abs].chars().next_back();
        if prev.is_some_and(|c| c.is_ascii_alphanumeric() || c == '-') {
            search_from = abs + needle.len();
            continue;
        }
        let val_start = abs + needle.len();
        let rest = tag[val_start..].trim_start();
        let (quote, after_quote) = if let Some(stripped) = rest.strip_prefix('"') {
            ('"', stripped)
        } else if let Some(stripped) = rest.strip_prefix('\'') {
            ('\'', stripped)
        } else {
            let end = rest
                .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
                .unwrap_or(rest.len());
            return Some(decode_html_entities(&rest[..end]));
        };
        let end = after_quote.find(quote)?;
        return Some(decode_html_entities(&after_quote[..end]));
    }
    None
}

fn decode_html_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

fn parse_width_fraction(raw: Option<String>) -> Option<f32> {
    let s = raw?;
    let trimmed = s.trim();
    let pct = trimmed.strip_suffix('%')?.trim().parse::<f32>().ok()?;
    if pct > 0.0 && pct <= 100.0 {
        Some((pct / 100.0).clamp(0.04, 1.0))
    } else {
        None
    }
}

fn parse_picture_image(
    inner: &str,
    base_url: &str,
    link: Option<String>,
    is_dark: bool,
) -> Option<ProfileImage> {
    let mut dark_src: Option<String> = None;
    let mut light_src: Option<String> = None;
    let mut fallback_src: Option<String> = None;
    let mut alt = String::new();
    let mut width_fraction: Option<f32> = None;

    let mut cursor = 0;
    while let Some(open_rel) = inner[cursor..].find('<') {
        let open = cursor + open_rel;
        let Some(close_rel) = inner[open..].find('>') else {
            break;
        };
        let close = open + close_rel;
        let tag = &inner[open + 1..close];
        let lower = tag.trim_start().to_ascii_lowercase();

        if lower.starts_with("source") {
            let media = extract_attr(tag, "media").unwrap_or_default().to_ascii_lowercase();
            if let Some(srcset) = extract_attr(tag, "srcset") {
                let first_url = srcset.split(',').next().unwrap_or(&srcset).trim();
                let first_url = first_url.split_whitespace().next().unwrap_or(first_url);
                if media.contains("dark") {
                    dark_src = Some(first_url.to_owned());
                } else if media.contains("light") {
                    light_src = Some(first_url.to_owned());
                }
            }
        } else if lower.starts_with("img") {
            if let Some(src) = extract_attr(tag, "src") {
                fallback_src = Some(src);
            }
            if let Some(a) = extract_attr(tag, "alt") {
                alt = a;
            }
            width_fraction = parse_width_fraction(extract_attr(tag, "width"));
        }
        cursor = close + 1;
    }

    let chosen = if is_dark {
        dark_src.or(fallback_src).or(light_src)
    } else {
        light_src.or(fallback_src).or(dark_src)
    }?;

    Some(ProfileImage {
        url: resolve_url(&chosen, base_url),
        alt,
        link,
        width_fraction,
    })
}

fn parse_line_images(
    line: &str,
    base_url: &str,
    is_dark: bool,
) -> (Vec<ProfileImage>, String) {
    let mut images = Vec::new();
    let mut text = String::new();
    let mut current_link: Option<String> = None;
    let mut cursor = 0;

    while cursor < line.len() {
        let Some(open_rel) = line[cursor..].find('<') else {
            text.push_str(&line[cursor..]);
            break;
        };
        let open = cursor + open_rel;
        text.push_str(&line[cursor..open]);
        let Some(close_rel) = line[open..].find('>') else {
            break;
        };
        let close = open + close_rel;
        let tag = &line[open + 1..close];
        let trimmed = tag.trim_start();
        let lower = trimmed.to_ascii_lowercase();

        if lower.starts_with("a ") || lower == "a" {
            current_link = extract_attr(tag, "href").map(|h| resolve_url(&h, base_url));
            cursor = close + 1;
        } else if lower.starts_with("/a") {
            current_link = None;
            cursor = close + 1;
        } else if lower.starts_with("picture") {
            let after_open = close + 1;
            let rest_lower = line[after_open..].to_ascii_lowercase();
            if let Some(end_rel) = rest_lower.find("</picture>") {
                let inner = &line[after_open..after_open + end_rel];
                if let Some(img) =
                    parse_picture_image(inner, base_url, current_link.clone(), is_dark)
                {
                    images.push(img);
                }
                cursor = after_open + end_rel + "</picture>".len();
            } else {
                cursor = after_open;
            }
        } else if lower.starts_with("img") {
            if let Some(src) = extract_attr(tag, "src") {
                images.push(ProfileImage {
                    url: resolve_url(&src, base_url),
                    alt: extract_attr(tag, "alt").unwrap_or_default(),
                    link: current_link.clone(),
                    width_fraction: parse_width_fraction(extract_attr(tag, "width")),
                });
            }
            cursor = close + 1;
        } else {
            cursor = close + 1;
        }
    }

    // Also capture plain Markdown images: ![alt](url)
    let mut md_cursor = 0;
    let mut clean_text = String::new();
    while let Some(bang_rel) = text[md_cursor..].find("![") {
        let bang = md_cursor + bang_rel;
        clean_text.push_str(&text[md_cursor..bang]);
        let after_bang = bang + 2;
        if let Some(mid_rel) = text[after_bang..].find("](") {
            let alt = &text[after_bang..after_bang + mid_rel];
            let url_start = after_bang + mid_rel + 2;
            if let Some(end_rel) = text[url_start..].find(')') {
                let url = &text[url_start..url_start + end_rel];
                images.push(ProfileImage {
                    url: resolve_url(url, base_url),
                    alt: alt.to_owned(),
                    link: None,
                    width_fraction: None,
                });
                md_cursor = url_start + end_rel + 1;
                continue;
            }
        }
        clean_text.push_str("![");
        md_cursor = after_bang;
    }
    clean_text.push_str(&text[md_cursor..]);

    let final_text = decode_html_entities(&clean_text).trim().to_owned();
    (images, final_text)
}

/// Parses a GitHub profile README into native GPUI render blocks.
#[must_use]
pub(crate) fn parse_profile_readme_blocks(
    markdown: &str,
    username: &str,
    is_dark: bool,
) -> Vec<ProfileBlock> {
    let base_url = format!("https://raw.githubusercontent.com/{username}/{username}/HEAD/");
    let mut blocks = Vec::new();
    let mut centered = false;

    for raw_line in markdown.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("<div") && lower.contains("align=\"center\"") {
            centered = true;
            continue;
        }
        if lower == "</div>" {
            centered = false;
            continue;
        }
        if matches!(trimmed, "---" | "***" | "___") || lower.starts_with("<hr") {
            blocks.push(ProfileBlock::Rule);
            continue;
        }
        if trimmed.starts_with('#') {
            let level = trimmed.bytes().take_while(|b| *b == b'#').count().min(6) as u8;
            let text = trimmed[level as usize..].trim().to_owned();
            if !text.is_empty() {
                blocks.push(ProfileBlock::Heading { level, text });
                continue;
            }
        }

        let (images, text) = parse_line_images(trimmed, &base_url, is_dark);
        if !images.is_empty() {
            blocks.push(ProfileBlock::ImageRow { centered, images });
        }
        if !text.is_empty() {
            blocks.push(ProfileBlock::Paragraph { centered, text });
        }
    }

    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_dark_picture_variant_and_relative_assets() {
        let md = r#"<div align="center">
<picture><source media="(prefers-color-scheme: dark)" srcset="assets/hero-dark.svg"><img src="assets/hero-light.svg" width="100%" alt="Hi"></picture>
</div>"#;
        let blocks = parse_profile_readme_blocks(md, "MarkOne-dev", true);
        assert_eq!(blocks.len(), 1);
        match &blocks[0] {
            ProfileBlock::ImageRow { centered, images } => {
                assert!(*centered);
                assert_eq!(images.len(), 1);
                assert_eq!(
                    images[0].url,
                    "https://raw.githubusercontent.com/MarkOne-dev/MarkOne-dev/HEAD/assets/hero-dark.svg"
                );
                assert_eq!(images[0].width_fraction, Some(1.0));
                assert_eq!(images[0].alt, "Hi");
            }
            _ => panic!("expected image row"),
        }
    }

    #[test]
    fn captures_wrapping_anchor_links_on_social_badges() {
        let md = r#"<a href="https://t.me/markonedev"><picture><source media="(prefers-color-scheme: dark)" srcset="assets/tg-dark.svg"><img src="assets/tg-light.svg" width="18%" alt="telegram"></picture></a>"#;
        let blocks = parse_profile_readme_blocks(md, "MarkOne-dev", false);
        match &blocks[0] {
            ProfileBlock::ImageRow { images, .. } => {
                assert_eq!(images[0].link.as_deref(), Some("https://t.me/markonedev"));
                assert!(images[0].url.ends_with("assets/tg-light.svg"));
            }
            _ => panic!("expected image row"),
        }
    }
}
