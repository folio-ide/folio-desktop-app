//! Offline scientific quantity and unit formatting for Typst (`m/s^2` -> `m/s#super[2]`,
//! SI symbols such as `degC` -> `°C`, `ohm` -> `Ω`, `u` -> `μ`).

use std::fmt::Write as _;

/// Attempts to parse an inline quantity/unit token such as `` `qty:9,8 m/s^2` `` or
/// `{qty: 9,8 m/s^2}` at the start of `input`.
/// Returns `Some((rendered_typst, consumed_bytes))` on match.
#[must_use]
pub fn try_parse_inline_qty(input: &str) -> Option<(String, usize)> {
    let (inner, consumed) = if let Some(rest) = input.strip_prefix("`qty:") {
        let end = rest.find('`')?;
        (&rest[..end], 5 + end + 1)
    } else if let Some(rest) = input.strip_prefix("{qty:") {
        let end = rest.find('}')?;
        (&rest[..end], 5 + end + 1)
    } else {
        return None;
    };

    let trimmed = inner.trim();
    if trimmed.is_empty() {
        return None;
    }

    let (value, unit) = match trimmed.find(char::is_whitespace) {
        Some(ws) => (trimmed[..ws].trim(), trimmed[ws..].trim()),
        None => (trimmed, ""),
    };

    Some((render_typst_qty(value, unit), consumed))
}

/// Renders a numeric value and unit expression into native Typst markup with proper
/// non-breaking thin spacing, exponents (`^2` -> `#super[2]`), and SI symbols.
#[must_use]
pub fn render_typst_qty(value: &str, unit: &str) -> String {
    let safe_val = escape_typst(value.trim());
    if unit.trim().is_empty() {
        return safe_val;
    }
    let formatted_unit = format_unit_expr(unit.trim());
    format!("{safe_val}\u{202F}{formatted_unit}")
}

fn format_unit_expr(unit: &str) -> String {
    let mut out = String::with_capacity(unit.len() + 16);
    let bytes = unit.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'^' {
            i += 1;
            if i < bytes.len() && bytes[i] == b'{' {
                if let Some(close) = unit[i + 1..].find('}') {
                    let exp = &unit[i + 1..i + 1 + close];
                    let _ = write!(out, "#super[{}]", escape_typst(exp));
                    i += close + 2;
                    continue;
                }
            }
            let start = i;
            if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
                i += 1;
            }
            while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
                i += 1;
            }
            let exp = &unit[start..i];
            if !exp.is_empty() {
                let _ = write!(out, "#super[{}]", escape_typst(exp));
            }
            continue;
        }

        if b == b'*' {
            out.push('·');
            i += 1;
            continue;
        }

        if b.is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                i += 1;
            }
            out.push_str(&map_si_symbol(&unit[start..i]));
            continue;
        }

        let Some(ch) = unit[i..].chars().next() else {
            break;
        };
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn map_si_symbol(sym: &str) -> String {
    match sym {
        "degC" => "°C".to_owned(),
        "degF" => "°F".to_owned(),
        "deg" => "°".to_owned(),
        "ohm" | "Ohm" => "Ω".to_owned(),
        "u" => "μ".to_owned(),
        _ if sym.len() >= 2 && sym.starts_with('u') => format!("μ{}", &sym[1..]),
        _ => sym.to_owned(),
    }
}

fn escape_typst(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 4);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_scientific_units_with_exponents_and_si_symbols() {
        assert_eq!(
            try_parse_inline_qty("`qty:9,8 m/s^2`"),
            Some(("9,8\u{202F}m/s#super[2]".to_owned(), 15))
        );
        assert_eq!(
            try_parse_inline_qty("{qty: 25 degC}"),
            Some(("25\u{202F}°C".to_owned(), 14))
        );
        assert_eq!(
            try_parse_inline_qty("{qty: 100 um}"),
            Some(("100\u{202F}μm".to_owned(), 13))
        );
    }
}
