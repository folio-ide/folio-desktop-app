//! Shared Typst math equation scanning and non-Typst command detection.

/// An unrecognized non-Typst command (e.g. `\frac`, `\comando`) found inside a Typst equation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquationCommandIssue {
    /// Byte range of the unrecognized command relative to the equation expression.
    pub range: std::ops::Range<usize>,
    /// The unrecognized command text (e.g. `\frac`).
    pub command: String,
}

/// Byte span of an equation body inside a Markdown or Typst document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EquationSpan {
    /// Inclusive start byte offset of the equation body.
    pub start: usize,
    /// Exclusive end byte offset of the equation body.
    pub end: usize,
}

/// Attempts to parse an inline Typst math span starting at `input[0] == '$'`.
/// Returns `Some((inner_expr, consumed_bytes))` if valid inline math, or `None` for literal `$` (e.g. `$100`).
#[must_use]
pub fn try_parse_inline_math(input: &str) -> Option<(&str, usize)> {
    if !input.starts_with('$') || input.starts_with("$$") {
        return None;
    }
    let after_open = input.as_bytes().get(1).copied()?;
    if after_open.is_ascii_whitespace() {
        return None;
    }

    let bytes = input.as_bytes();
    let mut i = 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == b'$' {
            if i == 1 || input[1..i].ends_with(char::is_whitespace) {
                return None;
            }
            if after_open.is_ascii_digit()
                && bytes.get(i + 1).is_some_and(u8::is_ascii_digit)
            {
                return None;
            }
            return Some((&input[1..i], i + 1));
        }
        i += 1;
    }
    None
}

/// Scans a Typst math body for non-Typst backslash commands (e.g. `\frac`, `\alpha`,
/// `\unknown`), which Typst never uses as math commands. Valid functions, symbols, and `#let`
/// bindings are validated directly by the Typst compiler.
#[must_use]
pub fn find_unrecognized_equation_command(expr: &str) -> Option<EquationCommandIssue> {
    let bytes = expr.as_bytes();
    let mut i = 0;
    let mut in_string = false;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            in_string = !in_string;
            i += 1;
            continue;
        }
        if in_string {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }

        if b == b'\\'
            && let Some(&next) = bytes.get(i + 1)
        {
            if next.is_ascii_alphabetic() {
                if expr[i..].starts_with("\\u{") {
                    i += 3;
                    continue;
                }
                let start = i;
                let mut end = i + 1;
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
                {
                    end += 1;
                }
                return Some(EquationCommandIssue {
                    range: start..end,
                    command: expr[start..end].to_owned(),
                });
            }
            i += 2;
            continue;
        }

        i += 1;
    }

    None
}

/// Extracts all inline (`$...$`) and block (`$$...$$`, `$ ... $`) equation body spans from `text`,
/// skipping Markdown code fences (when `is_markdown` is true) and inline backtick code spans.
#[must_use]
pub fn extract_equation_spans(text: &str, is_markdown: bool) -> Vec<EquationSpan> {
    let mut spans = Vec::new();
    let mut offset = 0usize;
    let mut in_fence = false;
    let mut fence_char = '`';
    let mut fence_len = 0usize;
    let mut multiline_block_start: Option<usize> = None;

    for raw_line in text.split_inclusive('\n') {
        let line_len = raw_line.len();
        let line = raw_line.strip_suffix('\n').unwrap_or(raw_line);
        let line = line.strip_suffix('\r').unwrap_or(line);
        let trimmed = line.trim();

        if is_markdown {
            if !in_fence {
                if let Some(first) = trimmed.chars().next().filter(|&c| c == '`' || c == '~') {
                    let len = trimmed.chars().take_while(|&c| c == first).count();
                    if len >= 3 {
                        in_fence = true;
                        fence_char = first;
                        fence_len = len;
                        offset += line_len;
                        continue;
                    }
                }
            } else {
                let count = trimmed.chars().take_while(|&c| c == fence_char).count();
                if count >= fence_len && trimmed[count..].trim().is_empty() {
                    in_fence = false;
                }
                offset += line_len;
                continue;
            }
        }

        if let Some(block_start) = multiline_block_start {
            if trimmed == "$$" {
                spans.push(EquationSpan {
                    start: block_start,
                    end: offset,
                });
                multiline_block_start = None;
            }
            offset += line_len;
            continue;
        }

        if trimmed == "$$" {
            multiline_block_start = Some(offset + line_len);
            offset += line_len;
            continue;
        }

        if trimmed.starts_with("$$") && trimmed.ends_with("$$") && trimmed.len() >= 4 {
            let lead_ws = line.len() - line.trim_start().len();
            let start = offset + lead_ws + 2;
            let end = offset + lead_ws + trimmed.len() - 2;
            spans.push(EquationSpan { start, end });
            offset += line_len;
            continue;
        }

        if trimmed.starts_with("$ ") && trimmed.ends_with(" $") && trimmed.len() > 3 {
            let lead_ws = line.len() - line.trim_start().len();
            let start = offset + lead_ws + 2;
            let end = offset + lead_ws + trimmed.len() - 2;
            spans.push(EquationSpan { start, end });
            offset += line_len;
            continue;
        }

        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'`'
                && let Some(end) = line[i + 1..].find('`')
            {
                i += end + 2;
                continue;
            }
            if bytes[i] == b'$'
                && let Some((inner, consumed)) = try_parse_inline_math(&line[i..])
            {
                let inner_start = i + 1;
                let inner_end = inner_start + inner.len();
                spans.push(EquationSpan {
                    start: offset + inner_start,
                    end: offset + inner_end,
                });
                i += consumed;
                continue;
            }
            i += 1;
        }

        offset += line_len;
    }

    spans
}
