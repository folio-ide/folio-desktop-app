//! Lossless AST-based discovery and span rewriting for any project's `style.typ`.
//!
//! Uses `typst-syntax` directly so any formatting, comment style, nested `let project(...)`,
//! color token naming, `set` rule, or custom block function is discovered dynamically without
//! hardcoding project-specific patterns.

use std::collections::BTreeMap;
use std::ops::Range;

use typst_syntax::ast::{self, AstNode as _};
use typst_syntax::{SyntaxKind, SyntaxNode, parse};

/// A discovered `#let <name> = rgb("#...")` color token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleColorToken {
    /// Original identifier name in `style.typ` (e.g. `color-primary`, `accent`).
    pub name: String,
    /// Human-friendly display label derived from `name` (e.g. `Primary`, `Accent`).
    pub label: String,
    /// Normalized `#RRGGBB` hex color literal.
    pub hex: String,
    /// Exact byte range of the `"#..."` string literal inside `rgb(...)` for surgical patching.
    pub value_range: Range<usize>,
}

/// A discovered scalar token (`#let <name> = <len|ratio|int|float|bool|str>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleValueToken {
    /// Original identifier name in `style.typ`.
    pub name: String,
    /// Raw Typst expression text (e.g. `2.2cm`, `0.7em`, `true`).
    pub value: String,
    /// Inferred UI control kind.
    pub kind: StyleArgKind,
    /// Exact byte range of the value expression for surgical patching.
    pub value_range: Range<usize>,
}

/// Value kind inferred from a Typst AST expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StyleArgKind {
    /// Quoted string literal (e.g. `"a4"`, `"es"`, `"Liberation Mono"`).
    String,
    /// Boolean literal (`true` / `false`).
    Bool,
    /// Color call (`rgb("#...")`).
    Color,
    /// Numeric / length / ratio literal (`10pt`, `2.2cm`, `0.7em`, `70%`).
    LengthOrNumber,
    /// Any other Typst expression (preserved read-only).
    Expression,
}

/// A single named argument discovered inside a `set <target>(...)` rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleSetArg {
    /// Argument name (e.g. `paper`, `margin`, `font`, `size`, `lang`, `region`, `leading`).
    pub name: String,
    /// Raw source value (or unquoted hex/string for simple literals).
    pub value: String,
    /// Inferred control kind.
    pub kind: StyleArgKind,
    /// Exact byte range of the argument's value expression for lossless patching.
    pub value_range: Range<usize>,
}

/// A discovered `set <target>(...)` rule anywhere in `style.typ`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleSetRule {
    /// Element target name (e.g. `page`, `text`, `par`, `list`, `enum`, `table`, `image`, `heading`).
    pub target: String,
    /// Optional wrapping `show` selector (e.g. `raw` for `show raw: set text(...)`).
    pub show_selector: Option<String>,
    /// Named arguments parsed from the rule.
    pub args: Vec<StyleSetArg>,
}

/// A discovered component / block helper function (`#let <name>(...) = ...`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleBlockDef {
    /// Function identifier (e.g. `callout`, `part-header`, `cover-page`, `divider`).
    pub name: String,
    /// Declared parameter names.
    pub params: Vec<String>,
}

/// Complete, project-agnostic model discovered from a `style.typ` file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StyleAstModel {
    /// All `#let <name> = rgb("#...")` color tokens.
    pub color_tokens: Vec<StyleColorToken>,
    /// All scalar `#let <name> = ...` tokens (lengths, numbers, booleans, strings).
    pub value_tokens: Vec<StyleValueToken>,
    /// All `set <target>(...)` rules (including nested inside `let project(...)` and `show`).
    pub set_rules: Vec<StyleSetRule>,
    /// All custom function blocks (`#let <name>(...)`).
    pub blocks: Vec<StyleBlockDef>,
}

impl StyleAstModel {
    /// Returns the first `set` rule matching `target` (optionally scoped by `show_selector`).
    #[must_use]
    pub fn find_set_rule(&self, target: &str, show_selector: Option<&str>) -> Option<&StyleSetRule> {
        self.set_rules
            .iter()
            .find(|r| r.target == target && r.show_selector.as_deref() == show_selector)
    }
}

fn humanize_token_name(name: &str) -> String {
    let trimmed = name
        .strip_prefix("color-")
        .or_else(|| name.strip_prefix("clr-"))
        .or_else(|| name.strip_prefix("c-"))
        .unwrap_or(name);
    let mut words = Vec::new();
    for part in trimmed.split(['-', '_']).filter(|p| !p.is_empty()) {
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            let mut word = String::new();
            word.push(first.to_ascii_uppercase());
            word.push_str(chars.as_str());
            words.push(word);
        }
    }
    if words.is_empty() {
        name.to_owned()
    } else {
        words.join(" ")
    }
}

fn normalize_hex(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"').trim_start_matches('#');
    if (trimmed.len() == 6 || trimmed.len() == 3)
        && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
    {
        let upper = trimmed.to_ascii_uppercase();
        if upper.len() == 3 {
            let bytes: Vec<char> = upper.chars().collect();
            return Some(format!(
                "#{}{}{}{}{}{}",
                bytes[0], bytes[0], bytes[1], bytes[1], bytes[2], bytes[2]
            ));
        }
        return Some(format!("#{upper}"));
    }
    None
}

fn node_range(src: &str, root: &SyntaxNode, target: &SyntaxNode) -> Option<Range<usize>> {
    let target_ptr = std::ptr::from_ref(target);
    find_offset_recursive(root, 0, target_ptr).and_then(|start| {
        let end = start + target.len();
        (end <= src.len() && src.is_char_boundary(start) && src.is_char_boundary(end))
            .then_some(start..end)
    })
}

fn node_text<'a>(src: &'a str, root: &SyntaxNode, node: &SyntaxNode) -> &'a str {
    node_range(src, root, node).map_or("", |r| &src[r])
}

fn find_offset_recursive(
    node: &SyntaxNode,
    offset: usize,
    target_ptr: *const SyntaxNode,
) -> Option<usize> {
    if std::ptr::from_ref(node) == target_ptr {
        return Some(offset);
    }
    let mut cursor = offset;
    for child in node.children() {
        if let Some(found) = find_offset_recursive(child, cursor, target_ptr) {
            return Some(found);
        }
        cursor += child.len();
    }
    None
}

fn extract_rgb_hex_and_range(
    src: &str,
    root: &SyntaxNode,
    expr: ast::Expr<'_>,
) -> Option<(String, Range<usize>)> {
    let ast::Expr::FuncCall(call) = expr else {
        return None;
    };
    let callee_text = node_text(src, root, call.callee().to_untyped()).trim();
    if callee_text != "rgb" {
        return None;
    }
    let first_arg = call.args().items().next()?;
    let ast::Arg::Pos(arg_expr) = first_arg else {
        return None;
    };
    let ast::Expr::Str(str_lit) = arg_expr else {
        return None;
    };
    let hex = normalize_hex(&str_lit.get())?;
    let range = node_range(src, root, str_lit.to_untyped())?;
    Some((hex, range))
}

fn classify_expr(src: &str, root: &SyntaxNode, expr: ast::Expr<'_>) -> StyleArgKind {
    match expr {
        ast::Expr::Str(_) => StyleArgKind::String,
        ast::Expr::Bool(_) => StyleArgKind::Bool,
        ast::Expr::Numeric(_) | ast::Expr::Int(_) | ast::Expr::Float(_) => {
            StyleArgKind::LengthOrNumber
        }
        ast::Expr::FuncCall(call)
            if node_text(src, root, call.callee().to_untyped()).trim() == "rgb" =>
        {
            StyleArgKind::Color
        }
        _ => StyleArgKind::Expression,
    }
}

fn visit_node(
    src: &str,
    root: &SyntaxNode,
    node: &SyntaxNode,
    show_selector: Option<&str>,
    model: &mut StyleAstModel,
) {
    match node.kind() {
        SyntaxKind::LetBinding => {
            if let Some(let_b) = ast::LetBinding::from_untyped(node) {
                match let_b.kind() {
                    ast::LetBindingKind::Normal(ast::Pattern::Normal(ast::Expr::Ident(ident))) => {
                        let name = ident.get().to_string();
                        if let Some(init) = let_b.init() {
                            if let Some((hex, value_range)) =
                                extract_rgb_hex_and_range(src, root, init)
                            {
                                model.color_tokens.push(StyleColorToken {
                                    label: humanize_token_name(&name),
                                    name,
                                    hex,
                                    value_range,
                                });
                            } else {
                                let kind = classify_expr(src, root, init);
                                if matches!(
                                    kind,
                                    StyleArgKind::Bool
                                        | StyleArgKind::LengthOrNumber
                                        | StyleArgKind::String
                                ) && let Some(range) = node_range(src, root, init.to_untyped())
                                {
                                    model.value_tokens.push(StyleValueToken {
                                        name,
                                        value: src[range.clone()].trim().to_owned(),
                                        kind,
                                        value_range: range,
                                    });
                                }
                            }
                        }
                    }
                    ast::LetBindingKind::Closure(closure_ident) => {
                        let name = closure_ident.get().to_string();
                        let mut params = Vec::new();
                        if let Some(ast::Expr::Closure(closure)) = let_b.init() {
                            for p in closure.params().children() {
                                let clean = node_text(src, root, p.to_untyped()).trim().to_owned();
                                if !clean.is_empty() {
                                    params.push(clean);
                                }
                            }
                        }
                        model.blocks.push(StyleBlockDef { name, params });
                    }
                    _ => {}
                }
            }
        }
        SyntaxKind::ShowRule => {
            if let Some(show) = ast::ShowRule::from_untyped(node) {
                let selector = show
                    .selector()
                    .map(|s| node_text(src, root, s.to_untyped()).trim().to_owned());
                let transform = show.transform();
                visit_node(
                    src,
                    root,
                    transform.to_untyped(),
                    selector.as_deref(),
                    model,
                );
                return;
            }
        }
        SyntaxKind::SetRule => {
            if let Some(set_r) = ast::SetRule::from_untyped(node) {
                let target = node_text(src, root, set_r.target().to_untyped())
                    .trim()
                    .to_owned();
                let mut args = Vec::new();
                for item in set_r.args().items() {
                    if let ast::Arg::Named(named) = item {
                        let arg_name = named.name().get().to_string();
                        let expr = named.expr();
                        let kind = classify_expr(src, root, expr);
                        if let Some(range) = node_range(src, root, expr.to_untyped()) {
                            let raw_value = src[range.clone()].trim().to_owned();
                            args.push(StyleSetArg {
                                name: arg_name,
                                value: raw_value,
                                kind,
                                value_range: range,
                            });
                        }
                    }
                }
                model.set_rules.push(StyleSetRule {
                    target,
                    show_selector: show_selector.map(ToOwned::to_owned),
                    args,
                });
            }
        }
        _ => {}
    }

    for child in node.children() {
        visit_node(src, root, child, show_selector, model);
    }
}

/// Parses any Typst `style.typ` source into a lossless, project-agnostic [`StyleAstModel`].
#[must_use]
pub fn parse_style_ast(src: &str) -> StyleAstModel {
    let root = parse(src);
    let mut model = StyleAstModel::default();
    visit_node(src, &root, &root, None, &mut model);
    model
}

/// Applies non-overlapping byte-range overrides to `src` in reverse offset order,
/// preserving every comment, blank line, indentation, and custom Typst expression verbatim.
#[must_use]
pub fn apply_span_overrides(src: &str, overrides: &BTreeMap<usize, (usize, String)>) -> String {
    let mut out = src.to_owned();
    for (&start, (end, replacement)) in overrides.iter().rev() {
        if *end <= out.len() && out.is_char_boundary(start) && out.is_char_boundary(*end) {
            out.replace_range(start..*end, replacement);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_color_tokens_rules_and_blocks_in_custom_academic_template() {
        let src = r##"
// Custom university template
#let color-primary = rgb("#1E3A8A")
#let color-danger = rgb("#B91C1C")
#let brand-accent = rgb("#0F766E")
#let base-gap = 1.2em

#let project(title: "", body) = {
  set page(paper: "a4", margin: 2.2cm)
  set text(size: 10pt, lang: "es", region: "PE", fill: rgb("#1E293B"))
  show raw: set text(font: "Liberation Mono")
  set par(justify: true, leading: 0.70em, spacing: 1.2em)
  set list(indent: 1em)
  set image(width: 70%)
  body
}

#let callout(title: none, body) = block[#title #body]
#let divider() = line(length: 100%)
"##;
        let model = parse_style_ast(src);

        assert_eq!(model.color_tokens.len(), 3);
        assert_eq!(model.color_tokens[0].name, "color-primary");
        assert_eq!(model.color_tokens[0].label, "Primary");
        assert_eq!(model.color_tokens[0].hex, "#1E3A8A");
        assert_eq!(model.color_tokens[2].name, "brand-accent");
        assert_eq!(model.color_tokens[2].label, "Brand Accent");

        let raw_text = model.find_set_rule("text", Some("raw")).expect("raw rule");
        assert_eq!(raw_text.args[0].name, "font");
        assert_eq!(raw_text.args[0].value, "\"Liberation Mono\"");

        let par = model.find_set_rule("par", None).expect("par rule");
        assert!(par.args.iter().any(|a| a.name == "spacing" && a.value == "1.2em"));

        let img = model.find_set_rule("image", None).expect("image rule");
        assert!(img.args.iter().any(|a| a.name == "width" && a.value == "70%"));

        assert!(model.blocks.iter().any(|b| b.name == "callout"));
        assert!(model.blocks.iter().any(|b| b.name == "divider"));
    }

    #[test]
    fn rewrites_only_targeted_color_span_without_touching_comments() {
        let src = "// Keep comment\n#let accent = rgb(\"#112233\")\n#let bg = rgb(\"#FFFFFF\")\n";
        let model = parse_style_ast(src);
        let accent = &model.color_tokens[0];
        let mut overrides = BTreeMap::new();
        overrides.insert(
            accent.value_range.start,
            (accent.value_range.end, "\"#AA00FF\"".to_owned()),
        );
        let patched = apply_span_overrides(src, &overrides);
        assert_eq!(
            patched,
            "// Keep comment\n#let accent = rgb(\"#AA00FF\")\n#let bg = rgb(\"#FFFFFF\")\n"
        );
    }

    #[test]
    fn handles_minimal_template_gracefully() {
        let src = "#set page(paper: \"us-letter\")\n#set text(font: \"Inter\", size: 11pt)\n";
        let model = parse_style_ast(src);
        assert!(model.color_tokens.is_empty());
        assert_eq!(model.set_rules.len(), 2);
        assert!(model.find_set_rule("page", None).is_some());
        assert!(model.find_set_rule("text", None).is_some());
    }
}
