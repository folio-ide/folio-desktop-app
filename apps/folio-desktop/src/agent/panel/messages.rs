//! Zed-inspired right-docked Agent Panel with threads, tool-call cards, permissions,
//! `@file` context mentions, workspace skills, and checkpoint restore.

use std::rc::Rc;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

fn pending_file_links() -> &'static Mutex<Vec<String>> {
    static QUEUE: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
    QUEUE.get_or_init(|| Mutex::new(Vec::new()))
}

/// Queues a `file://` link clicked inside `TextView::markdown` (which requires `Send + Sync`)
/// so `FolioShell::render` can open it directly inside Folio's editor.
pub(crate) fn queue_pending_file_link(url: String) {
    if let Ok(mut queue) = pending_file_links().lock() {
        queue.push(url);
    }
}

/// Drains queued `file://` links clicked from assistant Markdown messages.
pub(crate) fn drain_pending_file_links() -> Vec<String> {
    pending_file_links()
        .lock()
        .map(|mut q| std::mem::take(&mut *q))
        .unwrap_or_default()
}

use crate::icons::acp_agent_icon_element;
use folio_agent::infrastructure::threads::now_epoch_secs;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::bubble::{Bubble, BubbleVariant};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::hover_card::HoverCard;
use gpui_kit::component::message::{
    Message, MessageAlignment, MessageContent, MessageFooter, MessageHeader,
};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::shimmer::ShimmerText;
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, App, ElementId, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};

use super::pickers::model_provider_icon;
use super::types::{AgentChatEntry, AgentDiffCb, AgentArgCb};

fn render_assistant_icon(
    active_acp_id: Option<&str>,
    display_model: &str,
    cx: &App,
) -> gpui_kit::AnyElement {
    if let Some(acp_id) = active_acp_id {
        acp_agent_icon_element(acp_id, 13.0, cx)
    } else {
        model_provider_icon(display_model, cx)
    }
}

fn render_file_chip(
    id: ElementId,
    path_label: &str,
    on_open_file: Rc<AgentArgCb<String>>,
    cx: &App,
) -> gpui_kit::AnyElement {
    let basename = std::path::Path::new(path_label)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(path_label)
        .to_owned();
    let target = path_label.to_owned();
    div()
        .id(id)
        .h_flex()
        .items_center()
        .gap_1()
        .px_1p5()
        .py(px(2.0))
        .rounded(cx.theme().radius)
        .bg(cx.theme().secondary.opacity(0.65))
        .border_1()
        .border_color(cx.theme().border.opacity(0.55))
        .text_xs()
        .text_color(cx.theme().foreground.opacity(0.92))
        .cursor_pointer()
        .hover(|s| {
            s.bg(cx.theme().secondary)
                .border_color(cx.theme().primary.opacity(0.55))
        })
        .on_click(move |_, win, app| {
            app.stop_propagation();
            on_open_file(target.clone(), win, app);
        })
        .child(
            Icon::new(LucideIcon::FileText)
                .xsmall()
                .text_color(cx.theme().primary.opacity(0.85)),
        )
        .child(div().truncate().child(basename))
        .into_any_element()
}

fn is_known_file_ext(path: &str) -> bool {
    let clean = path.split("#L").next().unwrap_or(path);
    let clean = clean
        .rsplit_once(':')
        .filter(|(p, l)| !p.is_empty() && !l.is_empty() && l.chars().all(|c| c.is_ascii_digit()))
        .map_or(clean, |(p, _)| p);
    std::path::Path::new(clean)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "typ"
                    | "md"
                    | "tex"
                    | "qmd"
                    | "toml"
                    | "yml"
                    | "yaml"
                    | "json"
                    | "rs"
                    | "py"
                    | "bib"
                    | "css"
                    | "html"
                    | "js"
                    | "ts"
                    | "svg"
                    | "png"
                    | "jpg"
                    | "jpeg"
                    | "webp"
                    | "pdf"
            )
        })
}

/// Extracts unique workspace/file paths referenced in an assistant Markdown message
/// (from `file://` links, inline backticks, or bare path tokens) for clickable chips.
pub(super) fn extract_mentioned_files(markdown: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut push_unique = |candidate: String| {
        let trimmed = candidate
            .trim()
            .trim_matches(|c: char| matches!(c, '`' | '"' | '\'' | '(' | ')' | ',' | ';' | ':'));
        if trimmed.is_empty()
            || trimmed.starts_with("http://")
            || trimmed.starts_with("https://")
            || trimmed.starts_with("--")
            || trimmed.len() > 200
        {
            return;
        }
        if !is_known_file_ext(trimmed) {
            return;
        }
        // Avoid duplicating e.g. `style.typ` when `typst/templates/style.typ` is already present.
        let normalized = trimmed.trim_start_matches("file://").to_owned();
        let norm_name = std::path::Path::new(normalized.split("#L").next().unwrap_or(&normalized))
            .file_name()
            .and_then(|n| n.to_str());
        if let Some(name) = norm_name
            && found.iter().any(|existing| {
                existing == &normalized
                    || (existing.contains('/')
                        && !normalized.contains('/')
                        && std::path::Path::new(existing.split("#L").next().unwrap_or(existing))
                            .file_name()
                            .and_then(|n| n.to_str())
                            == Some(name))
            })
        {
            return;
        }
        if !normalized.contains('/')
            && found.iter().any(|existing| existing == &normalized)
        {
            return;
        }
        if found.len() < 8 {
            found.push(normalized);
        }
    };

    // 1. Markdown links containing `file://...`
    let mut rest = markdown;
    while let Some(pos) = rest.find("(file://") {
        let after = &rest[pos + 1..];
        if let Some(end) = after.find(')') {
            push_unique(after[..end].to_owned());
            rest = &after[end + 1..];
        } else {
            break;
        }
    }

    // 2. Backticked and bare tokens with known extensions (skipping fenced code blocks).
    let mut in_fence = false;
    for line in markdown.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        for token in line.split(|c: char| {
            c.is_whitespace() || matches!(c, '(' | ')' | '[' | ']' | '<' | '>' | ',' | ';')
        }) {
            let cleaned = token.trim_matches(|c: char| matches!(c, '`' | '"' | '\'' | '.'));
            if cleaned.contains('.') && !cleaned.contains("...") && is_known_file_ext(cleaned) {
                push_unique(cleaned.to_owned());
            }
        }
    }

    found
}

fn looks_like_file_path(s: &str) -> bool {
    let trimmed = s.trim();
    !trimmed.is_empty()
        && !trimmed.contains('\n')
        && !trimmed.contains(' ')
        && (trimmed.contains('/') || trimmed.contains('.'))
        && trimmed.len() <= 160
}

fn humanize_tool_call(name: &str, running: bool) -> &'static str {
    let lower = name.to_ascii_lowercase();
    if lower.contains("read") || lower.contains("view") || lower.contains("open") {
        if running { "Reading" } else { "Read" }
    } else if lower.contains("edit")
        || lower.contains("write")
        || lower.contains("patch")
        || lower.contains("replace")
    {
        if running { "Editing" } else { "Edited" }
    } else if lower.contains("compile") || lower.contains("build") || lower.contains("typst") {
        if running { "Compiling" } else { "Compiled" }
    } else if lower.contains("search")
        || lower.contains("grep")
        || lower.contains("find")
        || lower.contains("list")
    {
        if running { "Searching" } else { "Searched" }
    } else if lower.contains("run")
        || lower.contains("cmd")
        || lower.contains("bash")
        || lower.contains("shell")
        || lower.contains("exec")
    {
        if running { "Running" } else { "Ran" }
    } else if running {
        "Working"
    } else {
        "Done"
    }
}

#[expect(clippy::too_many_lines, clippy::too_many_arguments)]
pub(super) fn render_chat_entry(
    idx: usize,
    entry: &AgentChatEntry,
    assistant_label: &str,
    active_acp_id: Option<&str>,
    on_open_diff: &Rc<AgentDiffCb>,
    on_open_file: &Rc<AgentArgCb<String>>,
    on_toggle_expand: &Rc<AgentArgCb<usize>>,
    on_copy: &Rc<AgentArgCb<String>>,
    cx: &App,
) -> gpui_kit::AnyElement {
    match entry {
        AgentChatEntry::User { text, files } => {
            let bubble = Bubble::new()
                .with_variant(BubbleVariant::Secondary)
                .max_w(px(360.0))
                .overflow_hidden()
                .px_3()
                .py_2()
                .rounded(px(14.0))
                .v_flex()
                .gap_1p5()
                .children((!files.is_empty()).then(|| {
                    div()
                        .w_full()
                        .h_flex()
                        .flex_wrap()
                        .gap_1()
                        .children(files.iter().enumerate().map(|(f_idx, p)| {
                            let label = p.to_string_lossy().replace('\\', "/");
                            render_file_chip(
                                ElementId::Name(format!("agent-user-chip-{idx}-{f_idx}").into()),
                                &label,
                                Rc::clone(on_open_file),
                                cx,
                            )
                        }))
                }))
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .text_color(cx.theme().foreground)
                        .child(text.clone()),
                );

            Message::new()
                .id(ElementId::Name(format!("agent-msg-{idx}").into()))
                .alignment(MessageAlignment::End)
                .content(MessageContent::new().bubble(bubble))
                .into_any_element()
        }
        AgentChatEntry::Assistant { text, model } => {
            let cb_copy = Rc::clone(on_copy);
            let text_owned = text.clone();
            let raw_model = model
                .as_deref()
                .filter(|m| !m.trim().is_empty())
                .unwrap_or(assistant_label);
            let display_model = if raw_model.trim().is_empty() {
                "Assistant"
            } else {
                raw_model
            };
            let model_hover_name = display_model.to_owned();
            let acp_id_owned = active_acp_id.map(str::to_owned);
            let model_badge = div()
                .h_flex()
                .items_center()
                .gap_1p5()
                .cursor_default()
                .child(render_assistant_icon(active_acp_id, display_model, cx))
                .child(div().truncate().child(display_model.to_owned()));
            let model_hover = HoverCard::new(ElementId::Name(
                format!("agent-msg-model-hover-{idx}").into(),
            ))
            .anchor(Anchor::TopLeft)
            .open_delay(Duration::from_millis(350))
            .close_delay(Duration::from_millis(150))
            .trigger(model_badge)
            .content(move |_, _, cx| {
                div()
                    .v_flex()
                    .gap_1()
                    .max_w(px(240.0))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().popover_foreground)
                            .child(render_assistant_icon(
                                acp_id_owned.as_deref(),
                                &model_hover_name,
                                cx,
                            ))
                            .child(model_hover_name.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child("Assistant response · Select text or use Copy."),
                    )
            });

            let header = MessageHeader::new()
                .content_inset(false)
                .items_center()
                .child(model_hover);
            let md_view = TextView::markdown(
                ElementId::Name(format!("agent-md-{idx}").into()),
                SharedString::from(text.clone()),
            )
            .selectable(true)
            .on_link_click(|url, _, _, app| {
                if url.starts_with("file://") {
                    queue_pending_file_link(url.to_string());
                    app.refresh_windows();
                } else {
                    app.open_url(url);
                }
            });
            let body = Bubble::new()
                .with_variant(BubbleVariant::Ghost)
                .w_full()
                .child(div().w_full().min_w_0().child(md_view));
            let footer = MessageFooter::new()
                .content_inset(false)
                .child(
                    Button::new(ElementId::Name(format!("agent-copy-{idx}").into()))
                        .ghost()
                        .xsmall()
                        .icon(LucideIcon::Copy)
                        .on_click(move |_, win, app| {
                            cb_copy(text_owned.clone(), win, app);
                        }),
                );

            Message::new()
                .id(ElementId::Name(format!("agent-msg-{idx}").into()))
                .alignment(MessageAlignment::Start)
                .py_0p5()
                .header(header)
                .content(MessageContent::new().bubble(body))
                .footer(footer)
                .into_any_element()
        }
        AgentChatEntry::Thought { text, collapsed } => {
            let cb = Rc::clone(on_toggle_expand);
            let line_count = text.lines().count().max(1);
            let header = div()
                .w_full()
                .h_flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_1p5()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(Icon::new(LucideIcon::Sparkles).xsmall())
                        .child(format!("Thought · {line_count} lines")),
                )
                .child(
                    Icon::new(if *collapsed {
                        IconName::ChevronRight
                    } else {
                        IconName::ChevronDown
                    })
                    .xsmall()
                    .text_color(cx.theme().muted_foreground),
                );

            div()
                .id(ElementId::Name(format!("agent-msg-{idx}").into()))
                .w_full()
                .v_flex()
                .gap_1p5()
                .px_2()
                .py_1()
                .rounded(cx.theme().radius)
                .when(!*collapsed, |el| {
                    el.border_1()
                        .border_color(cx.theme().border.opacity(0.6))
                        .bg(cx.theme().background.opacity(0.4))
                })
                .hover(|s| s.bg(cx.theme().list_hover))
                .cursor_pointer()
                .on_click(move |_, win, app| cb(idx, win, app))
                .child(header)
                .children((!*collapsed).then(|| {
                    div()
                        .id(ElementId::Name(format!("agent-thought-body-{idx}").into()))
                        .w_full()
                        .max_h(px(220.0))
                        .overflow_y_scrollbar()
                        .pt_1()
                        .border_t_1()
                        .border_color(cx.theme().border.opacity(0.5))
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(
                            TextView::markdown(
                                ElementId::Name(format!("agent-thought-md-{idx}").into()),
                                SharedString::from(text.clone()),
                            )
                            .selectable(true),
                        )
                }))
                .into_any_element()
        }
        AgentChatEntry::ToolCall {
            name,
            summary,
            ok,
            output,
            expanded,
            diff,
            ..
        } => {
            let status_icon: gpui_kit::AnyElement = match ok {
                None => Spinner::new()
                    .xsmall()
                    .color(cx.theme().primary)
                    .into_any_element(),
                Some(true) => Icon::new(tool_action_icon(name, diff.is_some()))
                    .xsmall()
                    .text_color(cx.theme().muted_foreground)
                    .into_any_element(),
                Some(false) => Icon::new(LucideIcon::TriangleAlert)
                    .xsmall()
                    .text_color(cx.theme().danger)
                    .into_any_element(),
            };
            let display_detail = if summary.is_empty() {
                name.clone()
            } else {
                summary.clone()
            };
            let is_multiline = display_detail.contains('\n');
            let first_line = display_detail
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or("Command")
                .to_owned();
            let status_el: gpui_kit::AnyElement = match ok {
                None => ShimmerText::new("Running")
                    .id(ElementId::Name(format!("agent-tool-run-{idx}").into()))
                    .text_xs()
                    .into_any_element(),
                Some(true) => div().into_any_element(),
                Some(false) => div()
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child("Error")
                    .into_any_element(),
            };
            let expand_cb = Rc::clone(on_toggle_expand);
            let copy_cb = Rc::clone(on_copy);
            let detail_for_copy = display_detail.clone();
            let diff_stats = diff.as_ref().map(|(_, before, after)| {
                let b_lines = before.lines().count();
                let a_lines = after.lines().count();
                let added = a_lines.saturating_sub(b_lines);
                let removed = b_lines.saturating_sub(a_lines);
                (added, removed)
            });
            let verb = humanize_tool_call(name, ok.is_none());
            let target_el: gpui_kit::AnyElement = if is_multiline {
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(first_line.clone())
                    .into_any_element()
            } else if looks_like_file_path(&display_detail) {
                render_file_chip(
                    ElementId::Name(format!("agent-tool-chip-{idx}").into()),
                    &display_detail,
                    Rc::clone(on_open_file),
                    cx,
                )
            } else {
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(display_detail.clone())
                    .into_any_element()
            };
            let diff_btn = diff.clone().map(|(rel, before, after)| {
                let cb = Rc::clone(on_open_diff);
                Button::new(ElementId::Name(format!("agent-diff-{idx}").into()))
                    .ghost()
                    .xsmall()
                    .icon(LucideIcon::FileDiff)
                    .label("Diff")
                    .on_click(move |_, win, app| {
                        cb(rel.clone(), before.clone(), after.clone(), win, app);
                    })
            });
            let copy_btn = is_multiline.then(|| {
                Button::new(ElementId::Name(format!("agent-tool-copy-{idx}").into()))
                    .ghost()
                    .xsmall()
                    .icon(LucideIcon::Copy)
                    .tooltip("Copy script")
                    .on_click(move |_, win, app| {
                        copy_cb(detail_for_copy.clone(), win, app);
                    })
            });
            let code_lang = if first_line.contains("python") {
                "python"
            } else {
                "bash"
            };
            let code_md = is_multiline
                .then(|| format!("```{code_lang}\n{}\n```", display_detail.trim()));
            div()
                .id(ElementId::Name(format!("agent-msg-{idx}").into()))
                .w_full()
                .v_flex()
                .gap_1p5()
                .px_2()
                .py_1()
                .when(is_multiline, |el| {
                    el.py_1p5()
                        .border_1()
                        .border_color(cx.theme().border.opacity(0.6))
                        .bg(cx.theme().background.opacity(0.5))
                })
                .rounded(cx.theme().radius)
                .when(!is_multiline && (ok.is_none() || *expanded), |el| {
                    el.border_1().border_color(if ok.is_none() {
                        cx.theme().primary.opacity(0.35)
                    } else {
                        cx.theme().border.opacity(0.6)
                    })
                })
                .hover(|s| s.bg(cx.theme().list_hover))
                .cursor_pointer()
                .on_click(move |_, win, app| expand_cb(idx, win, app))
                .child(
                    div()
                        .w_full()
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .gap_1p5()
                                .min_w_0()
                                .flex_1()
                                .overflow_hidden()
                                .text_xs()
                                .text_color(if *ok == Some(false) {
                                    cx.theme().danger
                                } else {
                                    cx.theme().muted_foreground
                                })
                                .child(div().flex_shrink_0().child(status_icon))
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if *ok == Some(false) {
                                            cx.theme().danger
                                        } else {
                                            cx.theme().foreground.opacity(0.85)
                                        })
                                        .child(verb),
                                )
                                .child(target_el),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .h_flex()
                                .items_center()
                                .gap_1p5()
                                .when_some(diff_stats, |el, (added, removed)| {
                                    el.child(
                                        div()
                                            .h_flex()
                                            .items_center()
                                            .gap_1()
                                            .text_xs()
                                            .when(added > 0, |d| {
                                                d.child(
                                                    div()
                                                        .text_color(cx.theme().success)
                                                        .child(format!("+{added}")),
                                                )
                                            })
                                            .when(removed > 0, |d| {
                                                d.child(
                                                    div()
                                                        .text_color(cx.theme().danger)
                                                        .child(format!("−{removed}")),
                                                )
                                            }),
                                    )
                                })
                                .children(diff_btn)
                                .children(copy_btn)
                                .when(ok.is_none() || *ok == Some(false), |el| {
                                    el.child(status_el)
                                }),
                        ),
                )
                .when_some(code_md, |el, md| {
                    el.child(
                        div()
                            .id(ElementId::Name(format!("agent-tool-code-{idx}").into()))
                            .w_full()
                            .max_h(px(220.0))
                            .overflow_y_scrollbar()
                            .p_2()
                            .rounded(cx.theme().radius)
                            .bg(cx.theme().secondary.opacity(0.35))
                            .text_xs()
                            .child(
                                TextView::markdown(
                                    ElementId::Name(format!("agent-tool-code-md-{idx}").into()),
                                    SharedString::from(md),
                                )
                                .selectable(true),
                            ),
                    )
                })
                .children((*expanded && !output.is_empty()).then(|| {
                    div()
                        .id(ElementId::Name(format!("agent-tool-out-{idx}").into()))
                        .w_full()
                        .max_h(px(180.0))
                        .overflow_y_scrollbar()
                        .pt_1()
                        .border_t_1()
                        .border_color(cx.theme().border.opacity(0.5))
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(output.clone())
                }))
                .into_any_element()
        }
        AgentChatEntry::Error(err) => {
            let cb_copy = Rc::clone(on_copy);
            let err_owned = err.clone();
            div()
                .id(ElementId::Name(format!("agent-msg-{idx}").into()))
                .w_full()
                .v_flex()
                .gap_1p5()
                .p_2()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().danger)
                .child(
                    div()
                        .w_full()
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .gap_1()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().danger)
                                .child(
                                    Icon::new(LucideIcon::TriangleAlert)
                                        .xsmall()
                                        .text_color(cx.theme().danger),
                                )
                                .child("Error"),
                        )
                        .child(
                            Button::new(ElementId::Name(format!("agent-err-copy-{idx}").into()))
                                .ghost()
                                .xsmall()
                                .icon(LucideIcon::Copy)
                                .tooltip("Copy error")
                                .on_click(move |_, win, app| {
                                    cb_copy(err_owned.clone(), win, app);
                                }),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().danger)
                        .child(err.clone()),
                )
                .into_any_element()
        }
    }
}

pub(super) fn render_running_indicator(
    pulse_tick: u64,
    started_epoch: Option<u64>,
    active_tool: Option<&str>,
    cx: &App,
) -> impl IntoElement {
    let dots = match pulse_tick % 4 {
        0 => "",
        1 => ".",
        2 => "..",
        _ => "...",
    };
    let elapsed = started_epoch.map_or(0, |s| now_epoch_secs().saturating_sub(s));
    let label = match active_tool {
        Some(tool) => format!("Running {tool}{dots}"),
        None => format!("Thinking{dots}"),
    };

    div()
        .w_full()
        .v_flex()
        .gap_2()
        .px_2()
        .py_1()
        .child(
            div()
                .w_full()
                .h_flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_2()
                        .child(Spinner::new().xsmall().color(cx.theme().primary))
                        .child(
                            ShimmerText::new(label)
                                .id("agent-running-shimmer")
                                .duration(Duration::from_secs_f32(1.4))
                                .text_xs(),
                        ),
                )
                .children((elapsed > 0).then(|| {
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("{elapsed}s"))
                })),
        )
        .children(active_tool.is_none().then(|| {
            div()
                .w_full()
                .v_flex()
                .gap_1p5()
                .pt_0p5()
                .child(Skeleton::new().w_4_5().h(px(10.0)).rounded(cx.theme().radius))
                .child(
                    Skeleton::new()
                        .secondary()
                        .w_full()
                        .h(px(10.0))
                        .rounded(cx.theme().radius),
                )
                .child(Skeleton::new().w_3_5().h(px(10.0)).rounded(cx.theme().radius))
        }))
}

fn tool_action_icon(name: &str, has_diff: bool) -> LucideIcon {
    if has_diff {
        return LucideIcon::FileDiff;
    }
    match name {
        "folio_compile_and_preview" | "folio_export_pdf" => LucideIcon::Eye,
        "folio_switch_view" => LucideIcon::PanelLeft,
        "folio_set_theme" | "folio_list_themes_and_fonts" => LucideIcon::Palette,
        "folio_get_app_guide" => LucideIcon::BookOpen,
        "folio_git_status" | "folio_git_diff" | "folio_git_checkout_branch" => {
            LucideIcon::GitBranch
        }
        "folio_get_diagnostics" => LucideIcon::TriangleAlert,
        _ => {
            let lower = name.to_ascii_lowercase();
            if lower.contains("search") || lower.contains("grep") || lower.contains("find") {
                LucideIcon::Search
            } else if lower.contains("compile")
                || lower.contains("run")
                || lower.contains("cmd")
                || lower.contains("bash")
                || lower.contains("sh")
                || lower.contains("cargo")
                || lower.contains("typst")
                || lower.contains("terminal")
            {
                LucideIcon::Terminal
            } else {
                LucideIcon::FileText
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::extract_mentioned_files;

    #[test]
    fn extracts_file_links_and_deduplicates_basenames() {
        let md = "Ya quedó corregido en [typst/templates/style.typ](file:///repo/typst/templates/style.typ):\n- Revisar `style.typ` y `typst/main.typ`.\n- Ver https://example.com/foo.md no cuenta.";
        let files = extract_mentioned_files(md);
        assert!(files.iter().any(|f| f.ends_with("typst/templates/style.typ")));
        assert!(files.iter().any(|f| f == "typst/main.typ"));
        assert!(!files.iter().any(|f| f == "style.typ"));
        assert!(!files.iter().any(|f| f.contains("example.com")));
    }

    #[test]
    fn skips_fenced_code_blocks() {
        let md = "```bash\ncargo run -- foo.rs\n```\nEdita `chapters/intro.md`.";
        let files = extract_mentioned_files(md);
        assert_eq!(files, vec!["chapters/intro.md".to_owned()]);
    }
}

