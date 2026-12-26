//! Native Typst math equation parsing, validation, and rendering for Markdown documents.

use std::fmt::Write as _;

pub use folio_kernel::try_parse_inline_math;
use folio_kernel::find_unrecognized_equation_command;
use folio_settings::i18n::locales::{self, keys};
use folio_settings::i18n::{LocalizedMessage, Translator};

/// Kind of Typst equation placement in Markdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquationPlacement {
    Inline,
    Block,
}

fn localized_unknown_command_label(command: &str) -> String {
    let primary = locales::spanish();
    let fallback = locales::english();
    let translator = Translator::new(&primary, Some(&fallback));
    let msg = LocalizedMessage::new(keys::TYPST_EQUATION_UNKNOWN_CMD_MSG)
        .with_arg("command", command.to_owned());
    translator.format(&msg)
}

/// Renders a Typst equation (or a visible warning box if it contains an unrecognized command).
#[must_use]
pub fn render_typst_equation(expr: &str, placement: EquationPlacement) -> String {
    let trimmed = expr.trim();
    if let Some(issue) = find_unrecognized_equation_command(trimmed) {
        let safe_label = escape_typst_text(&localized_unknown_command_label(&issue.command));
        let safe_expr = escape_typst_text(trimmed);
        let badge = format!(
            "#box(fill: rgb(\"#fee2e2\"), stroke: 0.75pt + rgb(\"#dc2626\"), inset: (x: 5pt, y: 3pt), radius: 3pt)[#text(fill: rgb(\"#991b1b\"), size: 0.9em, weight: \"semibold\")[⚠ {safe_label}: {safe_expr}]]"
        );
        return match placement {
            EquationPlacement::Inline => badge,
            EquationPlacement::Block => format!("\n#align(center)[\n  {badge}\n]\n"),
        };
    }

    match placement {
        EquationPlacement::Inline => format!("${trimmed}$"),
        EquationPlacement::Block => format!("\n$ {trimmed} $\n"),
    }
}

fn escape_typst_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        match ch {
            '#' | '$' | '@' | '<' | '>' | '\\' | '*' | '_' | '[' | ']' | '`' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

fn push_protected_equation(
    replacements: &mut Vec<(String, String)>,
    expr: &str,
    placement: EquationPlacement,
) -> String {
    let token = format!("FOLIOTYPSTMATH{}TOKEN", replacements.len());
    replacements.push((token.clone(), render_typst_equation(expr, placement)));
    token
}

/// Replaces Typst math spans in `markdown` with alphanumeric placeholders before passing to Pandoc,
/// returning `(protected_markdown, rendered_replacements)`.
#[must_use]
pub fn protect_typst_math_for_pandoc(markdown: &str) -> (String, Vec<(String, String)>) {
    let lines: Vec<&str> = markdown.lines().collect();
    let mut protected = String::with_capacity(markdown.len() + 64);
    let mut replacements = Vec::new();
    let mut idx = 0;
    let mut in_fence = false;
    let mut fence_char = '`';
    let mut fence_len = 0usize;

    while idx < lines.len() {
        let line = lines[idx];
        let trimmed = line.trim();

        if !in_fence {
            if let Some(first) = trimmed.chars().next().filter(|&c| c == '`' || c == '~') {
                let len = trimmed.chars().take_while(|&c| c == first).count();
                if len >= 3 {
                    in_fence = true;
                    fence_char = first;
                    fence_len = len;
                    protected.push_str(line);
                    protected.push('\n');
                    idx += 1;
                    continue;
                }
            }
        } else {
            let count = trimmed.chars().take_while(|&c| c == fence_char).count();
            if count >= fence_len && trimmed[count..].trim().is_empty() {
                in_fence = false;
            }
            protected.push_str(line);
            protected.push('\n');
            idx += 1;
            continue;
        }

        if trimmed.starts_with("$$") && trimmed.ends_with("$$") && trimmed.len() >= 4 {
            let inner = &trimmed[2..trimmed.len() - 2];
            let token = push_protected_equation(&mut replacements, inner, EquationPlacement::Block);
            let _ = writeln!(protected, "\n{token}\n");
            idx += 1;
            continue;
        }

        if trimmed == "$$" {
            let mut end = idx + 1;
            let mut body = Vec::new();
            while end < lines.len() && lines[end].trim() != "$$" {
                body.push(lines[end]);
                end += 1;
            }
            if end < lines.len() {
                let token = push_protected_equation(
                    &mut replacements,
                    &body.join("\n"),
                    EquationPlacement::Block,
                );
                let _ = writeln!(protected, "\n{token}\n");
                idx = end + 1;
                continue;
            }
        }

        if trimmed.starts_with("$ ") && trimmed.ends_with(" $") && trimmed.len() > 3 {
            let inner = &trimmed[2..trimmed.len() - 2];
            let token = push_protected_equation(&mut replacements, inner, EquationPlacement::Block);
            let _ = writeln!(protected, "\n{token}\n");
            idx += 1;
            continue;
        }

        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'`'
                && let Some(end) = line[i + 1..].find('`')
            {
                protected.push_str(&line[i..i + 1 + end + 1]);
                i += end + 2;
                continue;
            }
            if bytes[i] == b'$'
                && let Some((inner, consumed)) = try_parse_inline_math(&line[i..])
            {
                let token =
                    push_protected_equation(&mut replacements, inner, EquationPlacement::Inline);
                protected.push_str(&token);
                i += consumed;
                continue;
            }
            let Some(ch) = line[i..].chars().next() else {
                break;
            };
            protected.push(ch);
            i += ch.len_utf8();
        }
        protected.push('\n');
        idx += 1;
    }

    (protected, replacements)
}

/// Restores protected Typst math placeholders in Pandoc's Typst output.
#[must_use]
pub fn restore_typst_math_from_pandoc(
    mut typst: String,
    replacements: &[(String, String)],
) -> String {
    for (token, rendered) in replacements {
        typst = typst.replace(token, rendered);
    }
    typst
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_inline_math_and_ignores_currency() {
        assert_eq!(try_parse_inline_math("$100."), None);
        assert_eq!(try_parse_inline_math("$50-$100"), None);
        assert_eq!(
            try_parse_inline_math("$x^2 + y^2$ rest"),
            Some(("x^2 + y^2", 11))
        );
    }

    #[test]
    fn renders_valid_and_highlighted_invalid_equations() {
        assert_eq!(
            render_typst_equation("alpha + beta", EquationPlacement::Inline),
            "$alpha + beta$"
        );
        assert_eq!(
            render_typst_equation("E = m c^2", EquationPlacement::Block),
            "\n$ E = m c^2 $\n"
        );
        let invalid = render_typst_equation("x + \\comando", EquationPlacement::Inline);
        assert!(invalid.contains("#box("));
        assert!(invalid.contains("\\comando"));
    }

    #[test]
    fn protects_and_restores_typst_math_for_pandoc() {
        let md = "Texto $sum_(i=1)^n i$ fin.\n\n$$ E = m c^2 $$\n";
        let (protected, replacements) = protect_typst_math_for_pandoc(md);
        assert!(!protected.contains("$sum_"));
        assert!(!protected.contains("$$"));
        let restored = restore_typst_math_from_pandoc(protected, &replacements);
        assert!(restored.contains("$sum_(i=1)^n i$"));
        assert!(restored.contains("$ E = m c^2 $"));
    }
}
