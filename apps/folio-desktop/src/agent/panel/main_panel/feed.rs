//! Zed-inspired right-docked Agent Panel with threads, tool-call cards, permissions,
//! `@file` context mentions, workspace skills, and checkpoint restore.


use folio_agent::infrastructure::skills::AgentSkill;
use folio_agent::infrastructure::threads::{
    ThreadKind, now_epoch_secs,
};
use folio_extensions::infrastructure::acp_registry::AcpAuthMethod;

use super::super::types::{AgentChatEntry, AgentPanelState};

pub(super) enum AgentFeedRow {
    AcpConnecting(String),
    AcpAuthPrompt {
        agent_name: String,
        methods: Vec<AcpAuthMethod>,
    },
    AcpTrustPrompt {
        agent_name: String,
        workspace_path: String,
    },
    ProviderBalanceError {
        provider_name: String,
        reason: String,
    },
    EmptyAcpConnected(String),
    EmptySkills(Vec<AgentSkill>),
    WorkGroup {
        group_start: usize,
        entries: Vec<AgentChatEntry>,
        expanded: bool,
        running: bool,
        worked_secs: Option<u64>,
    },
    Entry {
        idx: usize,
        entry: AgentChatEntry,
    },
    RunningIndicator {
        pulse_tick: u64,
        started_epoch: Option<u64>,
    },
    PendingPermission {
        command: String,
    },
}

pub(super) fn build_agent_feed_rows(state: &AgentPanelState) -> Vec<AgentFeedRow> {
    let mut rows = Vec::new();
    if let Some(thread) = state.current_thread() {
        if thread.acp_connecting {
            rows.push(AgentFeedRow::AcpConnecting(thread.title.clone()));
        }
        if let Some((agent_name, methods)) = &thread.acp_auth_prompt {
            rows.push(AgentFeedRow::AcpAuthPrompt {
                agent_name: agent_name.clone(),
                methods: methods.clone(),
            });
        }
        if let Some((agent_name, workspace_path)) = &thread.acp_trust_prompt {
            rows.push(AgentFeedRow::AcpTrustPrompt {
                agent_name: agent_name.clone(),
                workspace_path: workspace_path.clone(),
            });
        }
        if let Some((provider_name, reason)) = &thread.provider_balance_error {
            rows.push(AgentFeedRow::ProviderBalanceError {
                provider_name: provider_name.clone(),
                reason: reason.clone(),
            });
        }
        if thread.entries.is_empty()
            && !thread.acp_connecting
            && thread.acp_auth_prompt.is_none()
            && thread.acp_trust_prompt.is_none()
        {
            if matches!(thread.kind, ThreadKind::AcpAgent { .. }) {
                rows.push(AgentFeedRow::EmptyAcpConnected(thread.title.clone()));
            } else {
                rows.push(AgentFeedRow::EmptySkills(state.skills.clone()));
            }
        } else {
            let mut idx = 0;
            let total_entries = thread.entries.len();
            while idx < total_entries {
                if matches!(
                    thread.entries[idx],
                    AgentChatEntry::Thought { .. } | AgentChatEntry::ToolCall { .. }
                ) {
                    let group_start = idx;
                    while idx < total_entries
                        && matches!(
                            thread.entries[idx],
                            AgentChatEntry::Thought { .. } | AgentChatEntry::ToolCall { .. }
                        )
                    {
                        idx += 1;
                    }
                    let is_tail_group = idx == total_entries;
                    let group_running = is_tail_group && state.running;
                    let expanded = thread.expanded_work_groups.contains(&group_start);
                    let worked_secs = if group_running {
                        state
                            .turn_started_epoch
                            .map(|s| now_epoch_secs().saturating_sub(s))
                    } else if is_tail_group {
                        thread.last_worked_secs
                    } else {
                        None
                    };
                    rows.push(AgentFeedRow::WorkGroup {
                        group_start,
                        entries: thread.entries[group_start..idx].to_vec(),
                        expanded,
                        running: group_running,
                        worked_secs,
                    });
                } else {
                    rows.push(AgentFeedRow::Entry {
                        idx,
                        entry: thread.entries[idx].clone(),
                    });
                    idx += 1;
                }
            }
        }
        let has_tail_work = thread.entries.last().is_some_and(|e| {
            matches!(
                e,
                AgentChatEntry::Thought { .. } | AgentChatEntry::ToolCall { .. }
            )
        });
        if state.running && !has_tail_work {
            rows.push(AgentFeedRow::RunningIndicator {
                pulse_tick: state.pulse_tick,
                started_epoch: state.turn_started_epoch,
            });
        }
    }
    if let Some((_, cmd)) = &state.pending_permission {
        rows.push(AgentFeedRow::PendingPermission {
            command: cmd.clone(),
        });
    }
    rows
}

/// Returns `(active_thread_id, row_count, tail_signature)` for syncing `MessageScrollerState`.
#[must_use]
pub fn agent_feed_sync_signature(state: &AgentPanelState) -> (String, usize, usize) {
    let rows = build_agent_feed_rows(state);
    let thread_id = state
        .current_thread()
        .map(|t| t.id.clone())
        .unwrap_or_default();
    let tail_sig = rows.last().map_or(0, |row| match row {
        AgentFeedRow::Entry { entry, .. } => match entry {
            AgentChatEntry::Assistant { text, .. } | AgentChatEntry::Error(text) => text.len(),
            AgentChatEntry::User { text, files } => text.len().saturating_add(files.len()),
            AgentChatEntry::Thought { text, collapsed } => {
                text.len().saturating_add(usize::from(*collapsed))
            }
            AgentChatEntry::ToolCall {
                output,
                expanded,
                ok,
                ..
            } => output
                .len()
                .saturating_add(usize::from(*expanded) << 1)
                .saturating_add(ok.map_or(0, |v| if v { 4 } else { 8 })),
        },
        AgentFeedRow::WorkGroup {
            entries, expanded, ..
        } => entries
            .iter()
            .map(|e| match e {
                AgentChatEntry::Thought { text, collapsed } => {
                    text.len().saturating_add(usize::from(*collapsed))
                }
                AgentChatEntry::ToolCall {
                    output,
                    expanded: item_exp,
                    ..
                } => output.len().saturating_add(usize::from(*item_exp)),
                _ => 1,
            })
            .sum::<usize>()
            .saturating_add(usize::from(*expanded) << 16),
        AgentFeedRow::RunningIndicator { pulse_tick, .. } => {
            usize::try_from(*pulse_tick % 16).unwrap_or(0)
        }
        AgentFeedRow::AcpConnecting(t) | AgentFeedRow::EmptyAcpConnected(t) => t.len(),
        AgentFeedRow::AcpAuthPrompt { methods, .. } => methods.len(),
        AgentFeedRow::AcpTrustPrompt { workspace_path, .. } => workspace_path.len(),
        AgentFeedRow::ProviderBalanceError { reason, .. } => reason.len(),
        AgentFeedRow::EmptySkills(skills) => skills.len(),
        AgentFeedRow::PendingPermission { command } => command.len(),
    });
    (thread_id, rows.len(), tail_sig)
}


use std::rc::Rc;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_kit::component::Sizable as _;
use gpui_kit::gpui::{Context, Entity, FontWeight, Hsla, IntoElement, ParentElement as _, Styled as _, div};
use super::super::messages::{render_chat_entry, render_running_indicator};
use super::super::threads_sidebar::{render_empty_agent_state, render_work_group};
use super::super::types::{self};
use super::acp_cards::{render_acp_auth_prompt_card, render_acp_connecting_card, render_acp_trust_prompt_card, render_provider_balance_error_card};

pub fn render_agent_feed_scroller<V: 'static>(
    state: &AgentPanelState,
    scroller: &Entity<MessageScrollerState>,
    active_model: &str,
    content_max_w: Option<f32>,
    bottom_fade: Hsla,
    auth_texts: Option<&types::AcpAuthTexts>,
    balance_texts: Option<&types::ProviderBalanceTexts>,
    auth_acp_rc: &Rc<types::AgentArgCb<String>>,
    login_term_rc: &Rc<types::AgentClickCb>,
    cancel_acp_rc: &Rc<types::AgentClickCb>,
    trust_acp_rc: &Rc<types::AgentClickCb>,
    retry_provider_rc: &Rc<types::AgentClickCb>,
    change_model_rc: &Rc<types::AgentClickCb>,
    toggle_skill_rc: &Rc<types::AgentArgCb<String>>,
    toggle_work_group_rc: &Rc<types::AgentArgCb<usize>>,
    open_diff_rc: &Rc<types::AgentDiffCb>,
    open_file_rc: &Rc<types::AgentArgCb<String>>,
    toggle_expand_rc: &Rc<types::AgentArgCb<usize>>,
    copy_text_rc: &Rc<types::AgentArgCb<String>>,
    respond_perm_rc: &Rc<types::AgentArgCb<bool>>,
    _cx: &Context<V>,
) -> impl IntoElement + use<V> {
    let active_thread = state.current_thread();
    let active_acp_id = active_thread.and_then(|t| match &t.kind {
        ThreadKind::AcpAgent { id, .. } => Some(id.clone()),
        _ => None,
    });
    let feed_rows = Rc::new(build_agent_feed_rows(state));
    let assistant_label = active_thread
        .and_then(|t| match &t.kind {
            ThreadKind::AcpAgent { name, .. } => {
                let model_from_cfg = t
                    .acp_config_options
                    .iter()
                    .find(|o| o.id == "model" || o.category.as_deref() == Some("model"))
                    .and_then(|o| {
                        o.options
                            .iter()
                            .find(|v| v.value == o.current_value)
                            .map(|v| v.name.clone())
                    });
                let model_from_list = t.acp_current_model.as_deref().and_then(|cur| {
                    t.acp_models
                        .iter()
                        .find(|m| m.model_id == cur)
                        .map(|m| m.name.clone())
                });
                Some(
                    model_from_cfg
                        .or(model_from_list)
                        .or_else(|| t.acp_current_model.clone())
                        .unwrap_or_else(|| name.clone()),
                )
            }
            _ => None,
        })
        .unwrap_or_else(|| active_model.to_owned());

    let rows_rc = Rc::clone(&feed_rows);
    let auth_acp = Rc::clone(auth_acp_rc);
    let login_term = Rc::clone(login_term_rc);
    let cancel_acp = Rc::clone(cancel_acp_rc);
    let trust_acp = Rc::clone(trust_acp_rc);
    let retry_provider = Rc::clone(retry_provider_rc);
    let change_model = Rc::clone(change_model_rc);
    let toggle_skill = Rc::clone(toggle_skill_rc);
    let toggle_work_group = Rc::clone(toggle_work_group_rc);
    let open_diff = Rc::clone(open_diff_rc);
    let open_file = Rc::clone(open_file_rc);
    let toggle_expand = Rc::clone(toggle_expand_rc);
    let copy_text = Rc::clone(copy_text_rc);
    let respond_perm = Rc::clone(respond_perm_rc);
    let pulse_tick = state.pulse_tick;

    let auth_texts_owned = auth_texts.cloned();
    let balance_texts_owned = balance_texts.cloned();
    MessageScroller::new("agent-feed-scroller", scroller.clone(), move |row_idx, win, app| {
        let Some(row) = rows_rc.get(row_idx) else {
            return div().into_any_element();
        };

        let content = match row {
            AgentFeedRow::AcpConnecting(title) => {
                render_acp_connecting_card(title, Rc::clone(&cancel_acp), app)
            }
            AgentFeedRow::AcpAuthPrompt {
                agent_name,
                methods,
            } => render_acp_auth_prompt_card(
                agent_name,
                methods,
                auth_texts_owned.as_ref(),
                Rc::clone(&login_term),
                &auth_acp,
                &cancel_acp,
                app,
            ),
            AgentFeedRow::AcpTrustPrompt {
                agent_name,
                workspace_path,
            } => render_acp_trust_prompt_card(
                agent_name,
                workspace_path,
                Rc::clone(&trust_acp),
                &cancel_acp,
                app,
            ),
            AgentFeedRow::ProviderBalanceError {
                provider_name,
                reason,
            } => render_provider_balance_error_card(
                provider_name,
                reason,
                balance_texts_owned.as_ref(),
                Rc::clone(&retry_provider),
                Rc::clone(&change_model),
                app,
            ),
            AgentFeedRow::EmptyAcpConnected(title) => div()
                .w_full()
                .py_2()
                .text_xs()
                .text_color(app.theme().muted_foreground)
                .child(format!("Connected to {title} via ACP. Ready in workspace."))
                .into_any_element(),
            AgentFeedRow::EmptySkills(skills) => {
                render_empty_agent_state(skills, &toggle_skill, app).into_any_element()
            }
            AgentFeedRow::WorkGroup {
                group_start,
                entries,
                expanded,
                running,
                worked_secs,
            } => render_work_group(
                *group_start,
                entries,
                *expanded,
                *running,
                pulse_tick,
                *worked_secs,
                &toggle_work_group,
                &open_diff,
                &open_file,
                &toggle_expand,
                &copy_text,
                win,
                app,
            ),
            AgentFeedRow::Entry { idx, entry } => render_chat_entry(
                *idx,
                entry,
                &assistant_label,
                active_acp_id.as_deref(),
                &open_diff,
                &open_file,
                &toggle_expand,
                &copy_text,
                app,
            ),
            AgentFeedRow::RunningIndicator {
                pulse_tick,
                started_epoch,
            } => render_running_indicator(*pulse_tick, *started_epoch, None, app).into_any_element(),
            AgentFeedRow::PendingPermission { command } => {
                let allow_cb = Rc::clone(&respond_perm);
                let deny_cb = Rc::clone(&respond_perm);
                div()
                    .w_full()
                    .v_flex()
                    .gap_2()
                    .p_2p5()
                    .rounded(app.theme().radius)
                    .border_1()
                    .border_color(app.theme().warning)
                    .bg(app.theme().background)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(app.theme().foreground)
                            .child("Allow command execution?"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(app.theme().muted_foreground)
                            .child(command.clone()),
                    )
                    .child(
                        div()
                            .h_flex()
                            .justify_end()
                            .gap_1p5()
                            .child(
                                Button::new("agent-perm-deny")
                                    .outline()
                                    .xsmall()
                                    .label("Deny")
                                    .on_click(move |_, win, app| deny_cb(false, win, app)),
                            )
                            .child(
                                Button::new("agent-perm-allow")
                                    .primary()
                                    .xsmall()
                                    .label("Allow")
                                    .on_click(move |_, win, app| allow_cb(true, win, app)),
                            ),
                    )
                    .into_any_element()
            }
        };

        if let Some(max_w) = content_max_w {
            div()
                .w_full()
                .h_flex()
                .justify_center()
                .child(
                    div()
                        .w_full()
                        .max_w(gpui_kit::px(max_w))
                        .px_4()
                        .py_1()
                        .child(content),
                )
                .into_any_element()
        } else {
            div()
                .w_full()
                .px_3()
                .py_1()
                .child(content)
                .into_any_element()
        }
    })
    .size_full()
    .scrollbar(true)
    .jump_button(true)
    .with_jump_button_label("Jump to latest")
    .with_bottom_fade(bottom_fade)
}

