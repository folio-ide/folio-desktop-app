use super::super::super::*;
use folio_agent::infrastructure::threads::format_relative_age;
use gpui_kit::component::Icon;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::scroll::ScrollableElement as _;

impl FolioShell {
    pub(super) fn render_home_chat_history(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        const INITIAL_VISIBLE: usize = 5;
        let active_ws = self
            .home_selected_project
            .as_deref()
            .or_else(|| self.workspace.as_ref().map(folio_authoring::workspace::Workspace::root));
        let active_thread_id = self
            .agent_panel
            .current_thread()
            .map(|t| t.id.clone());
        let active_acp_session_id = self
            .agent_panel
            .current_thread()
            .and_then(|t| t.acp_session_id.clone());
        let groups: Vec<_> = self
            .agent_panel
            .thread_store
            .grouped_by_workspace(active_ws)
            .into_iter()
            .map(|(ws, threads)| {
                let non_empty: Vec<_> = threads
                    .into_iter()
                    .filter(|t| !t.messages.is_empty())
                    .collect();
                (ws, non_empty)
            })
            .filter(|(_, threads)| !threads.is_empty())
            .collect();
        let known_acp_ids: std::collections::HashSet<&str> = self
            .agent_panel
            .thread_store
            .threads
            .iter()
            .filter_map(|t| t.acp_session_id.as_deref())
            .collect();
        let remote_sessions: Vec<_> = self
            .agent_panel
            .acp_remote_sessions
            .iter()
            .filter(|s| !known_acp_ids.contains(s.session_id.as_str()))
            .cloned()
            .collect();

        let mut list = div()
            .id("home-chat-history-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scrollbar()
            .v_flex()
            .gap_3();

        if groups.is_empty() && remote_sessions.is_empty() {
            return list.child(
                div()
                    .px_2()
                    .py_1()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("No conversations yet"),
            );
        }

        for (ws_idx, (ws_path, threads)) in groups.into_iter().enumerate() {
            list = list.child(self.render_home_history_group(
                ws_idx,
                &ws_path,
                &threads,
                active_thread_id.as_deref(),
                INITIAL_VISIBLE,
                window,
                cx,
            ));
        }

        if !remote_sessions.is_empty() {
            list = list.child(Self::render_home_acp_sessions_group(
                &remote_sessions,
                active_acp_session_id.as_deref(),
                cx,
            ));
        }

        list
    }

    pub(super) fn render_home_new_conversation_btn(cx: &mut Context<Self>) -> impl IntoElement + use<> {
        ListItem::new("home-new-conversation")
            .rounded(cx.theme().radius)
            .on_click(cx.listener(|this, _, win, cx| {
                let kind = this.agent_panel.current_thread().map_or(
                    folio_agent::infrastructure::threads::ThreadKind::FolioAgent,
                    |t| t.kind.clone(),
                );
                this.start_new_agent_thread_kind(&kind, win, cx);
                this.home_section = HomeSection::Compose;
                this.home_agent_picker_open = false;
                this.home_project_picker_open = false;
                this.home_branch_picker_open = false;
                cx.notify();
            }))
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
                            .gap_2()
                            .child(Icon::new(IconName::Plus).small())
                            .child("New Conversation"),
                    )
                    .child(
                        div()
                            .px_1p5()
                            .py_0p5()
                            .rounded(cx.theme().radius)
                            .bg(cx.theme().secondary)
                            .text_size(px(10.0))
                            .text_color(cx.theme().muted_foreground)
                            .child("Ctrl+N"),
                    ),
            )
    }

    #[expect(clippy::too_many_arguments)]
    fn render_home_history_group(
        &self,
        ws_idx: usize,
        ws_path: &std::path::Path,
        threads: &[&folio_agent::infrastructure::threads::PersistedThread],
        active_thread_id: Option<&str>,
        initial_visible: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ws_name: SharedString = if ws_path.as_os_str().is_empty() {
            "General".to_owned()
        } else {
            ws_path.file_name().map_or_else(
                || ws_path.to_string_lossy().into_owned(),
                |n| n.to_string_lossy().into_owned(),
            )
        }
        .into();
        let expanded = self.home_history_expanded_ws.contains(ws_path);
        let total_threads = threads.len();
        let base_count = initial_visible.min(total_threads);
        let hidden_count = total_threads.saturating_sub(base_count);
        let ws_for_toggle = ws_path.to_path_buf();

        let mut group_el = div().w_full().v_flex().gap_0p5().child(
            div()
                .w_full()
                .px_2()
                .py_0p5()
                .h_flex()
                .items_center()
                .justify_between()
                .gap_1()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().muted_foreground)
                        .child(ws_name),
                ),
        );

        for (t_idx, thread) in threads.iter().take(base_count).enumerate() {
            let is_active = active_thread_id == Some(thread.id.as_str());
            group_el = group_el.child(Self::render_home_history_thread_row(
                ws_idx * 1000 + t_idx,
                thread,
                ws_path,
                is_active,
                cx,
            ));
        }

        if hidden_count > 0 {
            let extra_rows: Vec<_> = threads
                .iter()
                .enumerate()
                .skip(base_count)
                .map(|(t_idx, thread)| {
                    let is_active = active_thread_id == Some(thread.id.as_str());
                    Self::render_home_history_thread_row(
                        ws_idx * 1000 + t_idx,
                        thread,
                        ws_path,
                        is_active,
                        cx,
                    )
                })
                .collect();
            let extra_reveal = crate::shell::render::home::motion::reveal_presence(
                ("home-history-extra", ws_idx),
                expanded,
                move |_| div().w_full().v_flex().gap_0p5().children(extra_rows).into_any_element(),
                window,
                cx,
            );
            group_el = group_el.children(extra_reveal);
        }

        if total_threads > initial_visible {
            let label = if expanded {
                "Show Less".to_owned()
            } else {
                format!("Show {hidden_count} More")
            };
            group_el = group_el.child(
                ListItem::new(("home-history-more", ws_idx))
                    .rounded(cx.theme().radius)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.home_history_expanded_ws.remove(&ws_for_toggle) {
                            this.home_history_expanded_ws.insert(ws_for_toggle.clone());
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(label),
                    ),
            );
        }

        group_el
    }

    fn render_home_acp_sessions_group(
        sessions: &[folio_extensions::infrastructure::acp_registry::AcpSessionSummary],
        active_acp_session_id: Option<&str>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut group_el = div().w_full().v_flex().gap_0p5().child(
            div()
                .w_full()
                .px_2()
                .py_0p5()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().muted_foreground)
                .child("ACP Sessions"),
        );

        for (idx, session) in sessions.iter().take(10).enumerate() {
            let is_active = active_acp_session_id == Some(session.session_id.as_str());
            let title = session
                .title
                .as_deref()
                .filter(|t| !t.trim().is_empty())
                .unwrap_or(session.session_id.as_str())
                .to_owned();
            let s_owned = session.clone();
            group_el = group_el.child(
                ListItem::new(("home-history-acp", idx))
                    .rounded(cx.theme().radius)
                    .selected(is_active)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.resume_acp_session_summary(s_owned.clone(), cx);
                    }))
                    .child(
                        div()
                            .w_full()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .child(title),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(11.0))
                                    .text_color(cx.theme().primary)
                                    .child("Resume"),
                            ),
                    ),
            );
        }

        group_el
    }

    fn render_home_history_thread_row(
        item_ix: usize,
        thread: &folio_agent::infrastructure::threads::PersistedThread,
        ws_path: &std::path::Path,
        is_active: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let tid = thread.id.clone();
        let ws_for_click = ws_path.to_path_buf();
        let age = format_relative_age(thread.updated_epoch_secs);
        ListItem::new(("home-history-thread", item_ix))
            .rounded(cx.theme().radius)
            .selected(is_active)
            .on_click(cx.listener(move |this, _, win, cx| {
                if !ws_for_click.as_os_str().is_empty()
                    && this.home_selected_project.as_ref() != Some(&ws_for_click)
                {
                    this.select_home_project(Some(ws_for_click.clone()), cx);
                }
                this.select_persisted_agent_thread(&tid, win, cx);
                this.home_section = HomeSection::Compose;
                cx.notify();
            }))
            .child(
                div()
                    .w_full()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .child(thread.title.clone()),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(11.0))
                            .text_color(cx.theme().muted_foreground)
                            .child(age),
                    ),
            )
    }

}
