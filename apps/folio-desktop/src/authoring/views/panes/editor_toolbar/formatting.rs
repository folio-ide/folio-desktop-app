use std::ops::Range;

#[derive(Clone, Copy)]
pub(super) enum FormatAction {
    Heading,
    Bold,
    Italic,
    Link,
    List,
}

pub(super) fn apply_format_action(
    text: &str,
    sel: Range<usize>,
    is_typst: bool,
    action: FormatAction,
) -> (String, Range<usize>) {
    match action {
        FormatAction::Heading => {
            let prefix = if is_typst { "= " } else { "# " };
            toggle_line_prefix(text, sel, prefix)
        }
        FormatAction::Bold => {
            let (open, close) = if is_typst { ("*", "*") } else { ("**", "**") };
            toggle_inline_wrap(text, sel, open, close, "texto")
        }
        FormatAction::Italic => {
            let (open, close) = if is_typst { ("_", "_") } else { ("*", "*") };
            toggle_inline_wrap(text, sel, open, close, "texto")
        }
        FormatAction::Link => toggle_link(text, sel, is_typst),
        FormatAction::List => toggle_line_prefix(text, sel, "- "),
    }
}

pub(super) fn is_inline_wrap_active(
    text: &str,
    sel: Range<usize>,
    open: &str,
    close: &str,
) -> Option<(usize, usize)> {
    let s = sel.start.min(text.len());
    let e = sel.end.min(text.len());

    if s >= open.len()
        && e + close.len() <= text.len()
        && text.get(s - open.len()..s) == Some(open)
        && text.get(e..e + close.len()) == Some(close)
    {
        return Some((s - open.len(), e + close.len()));
    }

    if let Some(selected) = text.get(s..e)
        && selected.len() >= open.len() + close.len()
        && selected.starts_with(open)
        && selected.ends_with(close)
    {
        return Some((s, e));
    }

    if s == e {
        let line_start = text[..s].rfind('\n').map_or(0, |p| p + 1);
        let line_end = text[s..].find('\n').map_or(text.len(), |p| s + p);
        let before = &text[line_start..s];
        let after = &text[s..line_end];
        if let Some(rel_open) = before.rfind(open)
            && let Some(rel_close) = after.find(close)
        {
            return Some((line_start + rel_open, s + rel_close + close.len()));
        }
    }

    None
}

fn toggle_inline_wrap(
    text: &str,
    sel: Range<usize>,
    open: &str,
    close: &str,
    placeholder: &str,
) -> (String, Range<usize>) {
    if let Some((outer_start, outer_end)) = is_inline_wrap_active(text, sel.clone(), open, close) {
        let inner = &text[outer_start + open.len()..outer_end - close.len()];
        let mut out = String::with_capacity(text.len());
        out.push_str(&text[..outer_start]);
        out.push_str(inner);
        out.push_str(&text[outer_end..]);
        let new_sel = outer_start..outer_start + inner.len();
        return (out, new_sel);
    }

    let s = sel.start.min(text.len());
    let e = sel.end.min(text.len());
    let (inner, select_inner) = if s == e {
        (placeholder, true)
    } else {
        (&text[s..e], true)
    };
    let mut out = String::with_capacity(text.len() + open.len() + close.len() + inner.len());
    out.push_str(&text[..s]);
    out.push_str(open);
    out.push_str(inner);
    out.push_str(close);
    out.push_str(&text[e..]);
    let new_sel = if select_inner {
        s + open.len()..s + open.len() + inner.len()
    } else {
        s..s
    };
    (out, new_sel)
}

pub(super) fn is_link_active(
    text: &str,
    sel: Range<usize>,
    is_typst: bool,
) -> Option<(usize, usize, String)> {
    let s = sel.start.min(text.len());
    let e = sel.end.min(text.len());
    let line_start = text[..s].rfind('\n').map_or(0, |p| p + 1);
    let line_end = text[e..].find('\n').map_or(text.len(), |p| e + p);
    let line = &text[line_start..line_end];

    let mut pos = 0usize;
    while pos < line.len() {
        if is_typst {
            if let Some(rel) = line[pos..].find("#link(\"") {
                let start = pos + rel;
                if let Some(end_q) = line[start + 7..].find("\")[")
                    && let Some(end_b) = line[start + 7 + end_q + 3..].find(']')
                {
                    let label_start = start + 7 + end_q + 3;
                    let abs_start = line_start + start;
                    let abs_end = line_start + label_start + end_b + 1;
                    if s >= abs_start && e <= abs_end {
                        let label = line[label_start..label_start + end_b].to_owned();
                        return Some((abs_start, abs_end, label));
                    }
                    pos = label_start + end_b + 1;
                    continue;
                }
            }
            break;
        } else if let Some(rel) = line[pos..].find('[') {
            let start = pos + rel;
            if let Some(mid) = line[start + 1..].find("](")
                && let Some(end_p) = line[start + 1 + mid + 2..].find(')')
            {
                let abs_start = line_start + start;
                let abs_end = line_start + start + 1 + mid + 2 + end_p + 1;
                if s >= abs_start && e <= abs_end {
                    let label = line[start + 1..start + 1 + mid].to_owned();
                    return Some((abs_start, abs_end, label));
                }
                pos = start + 1 + mid + 2 + end_p + 1;
                continue;
            }
            pos = start + 1;
        } else {
            break;
        }
    }
    None
}

fn toggle_link(text: &str, sel: Range<usize>, is_typst: bool) -> (String, Range<usize>) {
    if let Some((abs_start, abs_end, label)) = is_link_active(text, sel.clone(), is_typst) {
        let mut out = String::with_capacity(text.len());
        out.push_str(&text[..abs_start]);
        out.push_str(&label);
        out.push_str(&text[abs_end..]);
        return (out, abs_start..abs_start + label.len());
    }
    let s = sel.start.min(text.len());
    let e = sel.end.min(text.len());
    let label = if s == e { "enlace" } else { &text[s..e] };
    let wrapped = if is_typst {
        format!("#link(\"https://\")[{label}]")
    } else {
        format!("[{label}](https://)")
    };
    let mut out = String::with_capacity(text.len() + wrapped.len());
    out.push_str(&text[..s]);
    out.push_str(&wrapped);
    out.push_str(&text[e..]);
    let new_sel = if is_typst {
        s + 7..s + 7 + "https://".len()
    } else {
        s + 1..s + 1 + label.len()
    };
    (out, new_sel)
}

pub(super) fn is_line_prefix_active(text: &str, sel: Range<usize>, prefix: &str) -> bool {
    let s = sel.start.min(text.len());
    let e = sel.end.min(text.len());
    let block_start = text[..s].rfind('\n').map_or(0, |p| p + 1);
    let block_end = text[e..].find('\n').map_or(text.len(), |p| e + p);
    let block = &text[block_start..block_end];
    let mut any = false;
    for line in block.split('\n') {
        if line.trim().is_empty() && block.contains('\n') {
            continue;
        }
        any = true;
        if !line.starts_with(prefix) {
            return false;
        }
    }
    any
}

fn toggle_line_prefix(text: &str, sel: Range<usize>, prefix: &str) -> (String, Range<usize>) {
    let s = sel.start.min(text.len());
    let e = sel.end.min(text.len());
    let block_start = text[..s].rfind('\n').map_or(0, |p| p + 1);
    let block_end = text[e..].find('\n').map_or(text.len(), |p| e + p);
    let block = &text[block_start..block_end];
    let all_prefixed = is_line_prefix_active(text, sel, prefix);

    let mut replaced = String::with_capacity(block.len() + 16);
    for (ix, line) in block.split('\n').enumerate() {
        if ix > 0 {
            replaced.push('\n');
        }
        if all_prefixed {
            replaced.push_str(line.strip_prefix(prefix).unwrap_or(line));
        } else if !line.trim().is_empty() || !block.contains('\n') {
            replaced.push_str(prefix);
            replaced.push_str(line);
        } else {
            replaced.push_str(line);
        }
    }

    let mut out = String::with_capacity(text.len() + 16);
    out.push_str(&text[..block_start]);
    out.push_str(&replaced);
    out.push_str(&text[block_end..]);
    let new_end = block_start + replaced.len();
    (out, block_start..new_end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bold_wraps_selection_and_toggles_off_on_second_press() {
        let input = "Bajó más de la mitad en los tres edificios.";
        let start = "Bajó ".len();
        let end = start + "más de la mitad".len();

        let (wrapped, sel_after) =
            apply_format_action(input, start..end, false, FormatAction::Bold);
        assert_eq!(wrapped, "Bajó **más de la mitad** en los tres edificios.");
        assert_eq!(&wrapped[sel_after.clone()], "más de la mitad");
        assert!(is_inline_wrap_active(&wrapped, sel_after.clone(), "**", "**").is_some());

        let (unwrapped, sel_final) =
            apply_format_action(&wrapped, sel_after, false, FormatAction::Bold);
        assert_eq!(unwrapped, input);
        assert_eq!(&unwrapped[sel_final], "más de la mitad");
    }

    #[test]
    fn link_list_and_heading_toggle_cleanly() {
        let (linked, link_sel) =
            apply_format_action("ver estudio", 4..11, false, FormatAction::Link);
        assert_eq!(linked, "ver [estudio](https://)");
        let (unlinked, _) = apply_format_action(&linked, link_sel, false, FormatAction::Link);
        assert_eq!(unlinked, "ver estudio");

        let (listed, list_sel) =
            apply_format_action("uno\ndos", 0..7, false, FormatAction::List);
        assert_eq!(listed, "- uno\n- dos");
        let (unlisted, _) = apply_format_action(&listed, list_sel, false, FormatAction::List);
        assert_eq!(unlisted, "uno\ndos");

        let (headed, h_sel) =
            apply_format_action("Título", 0..6, false, FormatAction::Heading);
        assert_eq!(headed, "# Título");
        let (unheaded, _) = apply_format_action(&headed, h_sel, false, FormatAction::Heading);
        assert_eq!(unheaded, "Título");
    }
}
