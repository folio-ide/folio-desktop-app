//! Minimalist, theme-aware desktop App Shell with workspace explorer, editor, and live preview.

use super::*;
use gpui_kit::AppContext as _;

pub(crate) mod home;
impl Render for FolioShell {
    #[expect(clippy::too_many_lines)]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(f32::from(
            self.config.general.ui_font_size_px.clamp(11, 24),
        )));
        let window_active = window.is_window_active();
        if !self.was_window_active && window_active {
            self.sync_external_changes_on_focus(window, cx);
        }
        self.flush_pending_editor_reloads(window, cx);
        self.drain_lsp_events(cx);
        for file_url in crate::agent::panel::drain_pending_file_links() {
            self.open_agent_file_ref(&file_url, window, cx);
        }
        if self.was_window_active
            && !window_active
            && matches!(
                self.config.editor.effective_auto_save_mode(),
                AutoSaveMode::OnWindowChange
                    | AutoSaveMode::OnFocusChange
                    | AutoSaveMode::AfterDelay
            )
        {
            self.save_all_dirty_buffers(cx);
        }
        self.was_window_active = window_active;
        let show_trust_banner = !self.trust_banner_dismissed
            && self
                .workspace
                .as_ref()
                .is_some_and(|ws| !self.is_workspace_trusted(ws.root()));
        let show_migration_banner = (self.migration_banner_visible
            || self.external_agent_snapshot.is_some())
            && self.workspace.is_some();
        let center_with_banner = if show_migration_banner || show_trust_banner {
            div()
                .relative()
                .size_full()
                .v_flex()
                .when(show_trust_banner, |el| {
                    el.child(Self::render_workspace_trust_banner(cx))
                })
                .when(show_migration_banner, |el| {
                    el.child(self.render_migration_banner(cx))
                })
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(self.render_editor_area(window, cx)),
                )
                .children(
                    (show_migration_banner && self.migration_menu_open)
                        .then(|| self.render_migration_menu(cx)),
                )
                .into_any_element()
        } else {
            self.render_editor_area(window, cx).into_any_element()
        };

        let show_bottom_dock = self.diagnostics_open || self.terminal.open;
        let active_bottom_tab = if self.diagnostics_open && self.terminal.open {
            self.bottom_dock_tab
        } else if self.terminal.open {
            BottomDockTab::Terminal
        } else {
            BottomDockTab::Issues
        };
        let diag_count_for_dock = if show_bottom_dock {
            self.unified_diagnostics().len()
        } else {
            0
        };

        let bottom_dock_panel = show_bottom_dock.then(|| {
            use gpui_kit::Anchor;
            use gpui_kit::assets::IconName as LucideIcon;
            use gpui_kit::component::Icon;
            use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
            use gpui_kit::component::tab::{Tab, TabBar};

            let all_unified = self.unified_diagnostics();
            let diag_rows: Vec<DiagnosticRow> = all_unified
                .iter()
                .map(DiagnosticRow::from_unified)
                .collect();
            let active_doc_id = self
                .pane_tree
                .focused()
                .and_then(|id| self.pane_tree.active_tab_of(id))
                .map(|tab| tab.document_id().as_str().to_owned());

            let has_active_filters = self.diagnostics_filter != DiagnosticsFilter::All
                || self.diagnostics_source_filter != DiagnosticsSourceFilter::All
                || self.diagnostics_active_file_only
                || !self.diagnostics_search_query.trim().is_empty();
            let has_issues = !diag_rows.is_empty();
            let file_ids: Vec<String> = {
                let mut set = std::collections::BTreeSet::new();
                for r in &diag_rows {
                    set.insert(r.doc_id.to_string());
                }
                set.into_iter().collect()
            };
            let all_collapsed = !file_ids.is_empty()
                && file_ids
                    .iter()
                    .all(|id| self.diagnostics_collapsed_files.contains(id));

            let body = if active_bottom_tab == BottomDockTab::Terminal && self.terminal.open {
                if self.terminal.tabs.is_empty() {
                    self.spawn_bottom_terminal_tab(None, cx);
                }
                self.render_bottom_terminal_panel(window, cx)
                    .unwrap_or_else(|| div().size_full().into_any_element())
            } else {
                use crate::intelligence::diagnostics_panel::{
                    DiagnosticClearFiltersCb, DiagnosticJumpCb, DiagnosticSendCb,
                    DiagnosticToggleFileCb, DiagnosticsPanelProps,
                };

                let shell_send = cx.entity();
                let on_send: DiagnosticSendCb = std::rc::Rc::new(move |text, win, app| {
                    shell_send.update(app, |this, cx| {
                        this.send_diagnostics_to_active_agent(&text, win, cx);
                    });
                });
                let shell_jump = cx.entity();
                let on_jump: DiagnosticJumpCb = std::rc::Rc::new(move |doc_id, line, col, win, app| {
                    shell_jump.update(app, |this, cx| {
                        this.jump_to_diagnostic(doc_id, line, col, win, cx);
                    });
                });
                let shell_file = cx.entity();
                let on_toggle_file: DiagnosticToggleFileCb =
                    std::rc::Rc::new(move |doc_id, _, app| {
                        shell_file.update(app, |this, cx| {
                            this.toggle_diagnostics_file_collapsed(doc_id, cx);
                        });
                    });
                let shell_clear = cx.entity();
                let on_clear_filters: DiagnosticClearFiltersCb =
                    std::rc::Rc::new(move |win, app| {
                        shell_clear.update(app, |this, cx| {
                            this.clear_diagnostics_filters(win, cx);
                        });
                    });

                render_diagnostics_panel(
                    DiagnosticsPanelProps {
                        empty_label: self.t(&LocalizedMessage::new(keys::DIAGNOSTICS_EMPTY)),
                        rows: diag_rows.clone(),
                        filter: self.diagnostics_filter,
                        source_filter: self.diagnostics_source_filter,
                        search_query: self.diagnostics_search_query.clone(),
                        active_file_only: self.diagnostics_active_file_only,
                        active_doc_id: active_doc_id.clone(),
                        collapsed_files: self.diagnostics_collapsed_files.clone(),
                        on_toggle_file,
                        on_clear_filters,
                        on_jump,
                        on_send_to_agent: on_send,
                    },
                    cx,
                )
                .into_any_element()
            };

            let issues_label = if diag_count_for_dock > 0 {
                format!(
                    "{} {}",
                    self.t(&LocalizedMessage::new(keys::DIAGNOSTICS_TITLE)),
                    diag_count_for_dock
                )
            } else {
                self.t(&LocalizedMessage::new(keys::DIAGNOSTICS_TITLE))
                    .to_string()
            };
            let selected_idx = usize::from(active_bottom_tab == BottomDockTab::Terminal);

            let right_controls = if active_bottom_tab == BottomDockTab::Issues {
                let shell_menu = cx.entity();
                let sev = self.diagnostics_filter;
                let src = self.diagnostics_source_filter;
                let scope_only = self.diagnostics_active_file_only;
                let has_active_doc = active_doc_id.is_some();
                let menu_file_ids = file_ids.clone();

                let send_all_text = diag_rows
                    .iter()
                    .map(crate::intelligence::diagnostics_panel::format_diagnostic_row)
                    .collect::<Vec<_>>()
                    .join("\n");

                div()
                    .h_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div().w(px(140.0)).child(
                            gpui_kit::component::input::Input::new(&self.diagnostics_search_input)
                                .xsmall()
                                .cleanable(true),
                        ),
                    )
                    .child(
                        div()
                            .relative()
                            .child(
                                Button::new("diagnostics-filter-menu")
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(LucideIcon::SlidersHorizontal).xsmall())
                                    .dropdown_menu_with_anchor(
                                        Anchor::TopRight,
                                        move |menu, _, _| {
                                            let sh = shell_menu.clone();
                                            let sh_err = shell_menu.clone();
                                            let sh_warn = shell_menu.clone();
                                            let sh_s_all = shell_menu.clone();
                                            let sh_s_eng = shell_menu.clone();
                                            let sh_s_ana = shell_menu.clone();
                                            let sh_s_lsp = shell_menu.clone();
                                            let sh_scope = shell_menu.clone();
                                            let sh_fold = shell_menu.clone();
                                            let sh_clear = shell_menu.clone();
                                            let fold_ids = menu_file_ids.clone();

                                            let mut m = menu
                                                .item(
                                                    PopupMenuItem::new("All severities")
                                                        .checked(sev == DiagnosticsFilter::All)
                                                        .on_click(move |_, _, cx| {
                                                            sh.update(cx, |this, cx| {
                                                                this.set_diagnostics_filter(
                                                                    DiagnosticsFilter::All,
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                )
                                                .item(
                                                    PopupMenuItem::new("Errors")
                                                        .checked(sev == DiagnosticsFilter::Errors)
                                                        .on_click(move |_, _, cx| {
                                                            sh_err.update(cx, |this, cx| {
                                                                this.set_diagnostics_filter(
                                                                    DiagnosticsFilter::Errors,
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                )
                                                .item(
                                                    PopupMenuItem::new("Warnings")
                                                        .checked(sev == DiagnosticsFilter::Warnings)
                                                        .on_click(move |_, _, cx| {
                                                            sh_warn.update(cx, |this, cx| {
                                                                this.set_diagnostics_filter(
                                                                    DiagnosticsFilter::Warnings,
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                )
                                                .separator()
                                                .item(
                                                    PopupMenuItem::new("Any source")
                                                        .checked(
                                                            src == DiagnosticsSourceFilter::All,
                                                        )
                                                        .on_click(move |_, _, cx| {
                                                            sh_s_all.update(cx, |this, cx| {
                                                                this.set_diagnostics_source_filter(
                                                                    DiagnosticsSourceFilter::All,
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                )
                                                .item(
                                                    PopupMenuItem::new("Typst")
                                                        .checked(
                                                            src == DiagnosticsSourceFilter::Engine,
                                                        )
                                                        .on_click(move |_, _, cx| {
                                                            sh_s_eng.update(cx, |this, cx| {
                                                                this.set_diagnostics_source_filter(
                                                                    DiagnosticsSourceFilter::Engine,
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                )
                                                .item(
                                                    PopupMenuItem::new("Diagrams")
                                                        .checked(
                                                            src
                                                                == DiagnosticsSourceFilter::Analyzer,
                                                        )
                                                        .on_click(move |_, _, cx| {
                                                            sh_s_ana.update(cx, |this, cx| {
                                                                this.set_diagnostics_source_filter(
                                                                    DiagnosticsSourceFilter::Analyzer,
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                )
                                                .item(
                                                    PopupMenuItem::new("LSP")
                                                        .checked(
                                                            src
                                                                == DiagnosticsSourceFilter::ExternalLsp,
                                                        )
                                                        .on_click(move |_, _, cx| {
                                                            sh_s_lsp.update(cx, |this, cx| {
                                                                this.set_diagnostics_source_filter(
                                                                    DiagnosticsSourceFilter::ExternalLsp,
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                );

                                            if has_active_doc || !fold_ids.is_empty() {
                                                m = m.separator();
                                            }
                                            if has_active_doc {
                                                m = m.item(
                                                    PopupMenuItem::new("Current file only")
                                                        .checked(scope_only)
                                                        .on_click(move |_, _, cx| {
                                                            sh_scope.update(cx, |this, cx| {
                                                                this.toggle_diagnostics_active_file_only(cx);
                                                            });
                                                        }),
                                                );
                                            }
                                            if !fold_ids.is_empty() {
                                                m = m.item(
                                                    PopupMenuItem::new(if all_collapsed {
                                                        "Expand all"
                                                    } else {
                                                        "Collapse all"
                                                    })
                                                    .on_click(move |_, _, cx| {
                                                        sh_fold.update(cx, |this, cx| {
                                                            this.toggle_all_diagnostics_files(
                                                                fold_ids.clone(),
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                                );
                                            }
                                            if has_active_filters {
                                                m = m.separator().item(
                                                    PopupMenuItem::new("Clear filters").on_click(
                                                        move |_, window, cx| {
                                                            sh_clear.update(cx, |this, cx| {
                                                                this.clear_diagnostics_filters(
                                                                    window, cx,
                                                                );
                                                            });
                                                        },
                                                    ),
                                                );
                                            }
                                            m
                                        },
                                    ),
                            )
                            .when(has_active_filters, |el| {
                                el.child(
                                    div()
                                        .absolute()
                                        .top(px(2.0))
                                        .right(px(2.0))
                                        .w(px(5.0))
                                        .h(px(5.0))
                                        .rounded_full()
                                        .bg(cx.theme().primary),
                                )
                            }),
                    )
                    .when(has_issues, |el| {
                        el.child(
                            Button::new("diagnostics-send-all")
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(LucideIcon::Sparkles).xsmall())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.send_diagnostics_to_active_agent(
                                        &send_all_text,
                                        window,
                                        cx,
                                    );
                                })),
                        )
                    })
                    .into_any_element()
            } else {
                div().into_any_element()
            };

            div()
                .size_full()
                .min_h_0()
                .v_flex()
                .bg(cx.theme().background)
                .border_t_1()
                .border_color(cx.theme().border)
                .overflow_hidden()
                .child(
                    div()
                        .w_full()
                        .h(px(34.0))
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .px_2()
                        .border_b_1()
                        .border_color(cx.theme().border.opacity(0.5))
                        .child(
                            TabBar::new("shell-bottom-dock-tabs")
                                .underline()
                                .selected_index(selected_idx)
                                .on_click(cx.listener(|this, idx: &usize, window, cx| {
                                    if *idx == 1 {
                                        this.terminal.open = true;
                                        this.bottom_dock_tab = BottomDockTab::Terminal;
                                        if this.terminal.tabs.is_empty() {
                                            this.spawn_bottom_terminal_tab(Some(window), cx);
                                        }
                                    } else {
                                        this.diagnostics_open = true;
                                        this.bottom_dock_tab = BottomDockTab::Issues;
                                    }
                                    cx.notify();
                                }))
                                .child(Tab::new().label(issues_label))
                                .child(Tab::new().label("Terminal")),
                        )
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .gap_1()
                                .child(right_controls)
                                .child(
                                    Button::new("shell-bottom-dock-close")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Close)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if this.bottom_dock_tab == BottomDockTab::Terminal
                                                && this.terminal.open
                                            {
                                                this.terminal.open = false;
                                                if this.diagnostics_open {
                                                    this.bottom_dock_tab = BottomDockTab::Issues;
                                                }
                                            } else {
                                                this.diagnostics_open = false;
                                                if this.terminal.open {
                                                    this.bottom_dock_tab = BottomDockTab::Terminal;
                                                }
                                            }
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
                .child(div().flex_1().min_h_0().w_full().child(body))
                .into_any_element()
        });

        let bottom_motion = cx.theme().motion_tokens().clone();
        let bottom_presence = gpui_kit::base::motion::Presence::new(
            "shell-bottom-dock-presence",
            show_bottom_dock,
        )
        .transition(
            gpui_kit::base::motion::Transition::new(bottom_motion.duration_fast)
                .easing(bottom_motion.easing_move)
                .reduced_motion(gpui_kit::base::motion::ReducedMotion::Finish),
        )
        .sample(window, cx);
        let bottom_progress = bottom_presence.progress.clamp(0.0, 1.0);
        let metrics = crate::layout_metrics::LayoutMetrics::from_window(window);

        let center_with_bottom = if self.terminal.open && self.terminal.zoomed {
            if let Some(dock) = bottom_dock_panel {
                div()
                    .size_full()
                    .overflow_hidden()
                    .child(dock)
                    .into_any_element()
            } else {
                center_with_banner
            }
        } else if let Some(dock) = bottom_dock_panel {
            let animated_dock = div()
                .size_full()
                .opacity(bottom_progress)
                .pt(px((1.0 - bottom_progress) * 10.0))
                .child(dock);
            v_resizable("shell-bottom-split")
                .child(
                    resizable_panel().child(
                        div()
                            .size_full()
                            .overflow_hidden()
                            .child(center_with_banner),
                    ),
                )
                .child(
                    resizable_panel()
                        .size(px(metrics.bottom_dock_height()))
                        .size_range(px(120.0)..px(metrics.bottom_dock_max_height()))
                        .child(animated_dock),
                )
                .into_any_element()
        } else {
            center_with_banner
        };

        let agent_dock_side = self.config.agent.dock_side;
        let center_and_agent = if self.agent_panel.open {
            let center_res = resizable_panel().child(center_with_bottom);
            let agent_res = resizable_panel()
                .size(px(360.0))
                .size_range(px(280.0)..px(560.0))
                .child(self.render_agent_dock(window, cx));
            let mut split = h_resizable("shell-agent-split");
            match agent_dock_side {
                DockSide::Right => {
                    split = split.child(center_res).child(agent_res);
                }
                DockSide::Left => {
                    split = split.child(agent_res).child(center_res);
                }
            }
            split.into_any_element()
        } else {
            center_with_bottom
        };

        let workspace = self.render_workspace_with_sidebar_motion(
            center_and_agent,
            agent_dock_side.opposite(),
            window,
            cx,
        );

        let title_bar = self.render_title_bar(window, cx).into_any_element();
        let status_bar = self.render_status_bar(cx).into_any_element();
        let app_menu = self
            .app_menu_open
            .then(|| self.render_app_menu(cx).into_any_element());
        let project_switcher = self
            .project_switcher_open
            .then(|| self.render_project_switcher(cx).into_any_element());
        let palette = self
            .palette_open
            .then(|| self.render_command_palette(cx).into_any_element());
        let branch_switcher = self
            .branch_switcher_open
            .then(|| self.render_branch_switcher(cx).into_any_element());
        let workspace_trust_modal = self
            .workspace_trust_modal_open
            .then(|| self.render_workspace_trust_modal(cx).into_any_element());
        let explorer_context_menu = self
            .explorer_context_menu
            .as_ref()
            .map(|(path, is_dir, pos)| {
                Self::render_explorer_context_menu(path.clone(), *is_dir, *pos, cx)
                    .into_any_element()
            });
        let center = workspace;

        let settings_modal = self.render_settings_modal(window, cx);
        let font_picker_modal = self.font_picker_target.map(|target| {
            self.render_font_picker_modal(target, window, cx)
                .into_any_element()
        });

        let image_lightbox_modal = match self.preview_image_path.clone() {
            Some(path) => {
                let needs_new = self
                    .assets_catalog
                    .lightbox_view
                    .as_ref()
                    .is_none_or(|view| view.read(cx).path() != &path);
                if needs_new {
                    let shell_entity = cx.entity();
                    let image_cache = self.assets_catalog.image_cache.clone();
                    let view = cx.new(|_| {
                        crate::authoring::views::panes::image_lightbox::ImageLightboxView::new(
                            path,
                            image_cache,
                            move |_, cx| {
                                shell_entity.update(cx, |this, cx| {
                                    this.preview_image_path = None;
                                    this.assets_catalog.lightbox_view = None;
                                    this.image_viewer_zoom = 1.0;
                                    this.image_viewer_pan = gpui_kit::gpui::Point::default();
                                    cx.notify();
                                });
                            },
                        )
                    });
                    self.assets_catalog.lightbox_view = Some(view);
                }
                self.assets_catalog
                    .lightbox_view
                    .clone()
                    .map(IntoElement::into_any_element)
            }
            None => {
                self.assets_catalog.lightbox_view = None;
                None
            }
        };

        let is_home_mode =
            (!self.editor_workspace_mode || self.workspace.is_none()) && !self.onboarding_open;
        let main_area = if self.onboarding_open {
            self.render_onboarding_wizard(window, cx)
        } else if is_home_mode {
            self.render_home_view(window, cx).into_any_element()
        } else {
            center
        };

        let mut root = div()
            .size_full()
            .relative()
            .v_flex()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(|this, _: &crate::keybindings::SaveActiveDocument, win, cx| {
                this.save_active_document(&gpui_kit::gpui::ClickEvent::default(), win, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::keybindings::OpenCommandPalette, win, cx| {
                this.open_palette(&gpui_kit::gpui::ClickEvent::default(), win, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::keybindings::OpenRecentProjects, win, cx| {
                this.toggle_project_switcher(&gpui_kit::gpui::ClickEvent::default(), win, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::keybindings::ToggleProjectSearch, win, cx| {
                this.show_search(&gpui_kit::gpui::ClickEvent::default(), win, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::keybindings::FindInFile, win, cx| {
                this.toggle_file_find(&gpui_kit::gpui::ClickEvent::default(), win, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::keybindings::UndoActiveEditor, win, cx| {
                this.dispatch_active_editor_action(gpui_kit::component::input::Undo, win, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::keybindings::RedoActiveEditor, win, cx| {
                this.dispatch_active_editor_action(gpui_kit::component::input::Redo, win, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::keybindings::CopyPdfSelection, _, cx| {
                if this.pdf_studio.open {
                    this.copy_pdf_selection(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &crate::keybindings::CloseActiveTab, win, cx| {
                if let Some(pane_id) = this.pane_tree.focused()
                    && let Some(tab) = this.pane_tree.active_tab_of(pane_id).cloned()
                {
                    this.close_pane_tab(pane_id, &tab, win, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &crate::keybindings::ToggleSidebar, win, cx| {
                this.toggle_sidebar(&gpui_kit::gpui::ClickEvent::default(), win, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::keybindings::OpenSettings, win, cx| {
                this.toggle_settings(&gpui_kit::gpui::ClickEvent::default(), win, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::keybindings::ToggleBottomTerminal, win, cx| {
                this.toggle_terminal(&gpui_kit::gpui::ClickEvent::default(), win, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::keybindings::SplitPaneVertical, win, cx| {
                if let Some(pane_id) = this.pane_tree.focused() {
                    this.split_pane_action(
                        pane_id,
                        crate::authoring::pane_tree::SplitAxis::Vertical,
                        win,
                        cx,
                    );
                }
            }))
            .on_action(cx.listener(|this, _: &crate::keybindings::ToggleAgentPanel, win, cx| {
                this.toggle_agent_panel(&gpui_kit::gpui::ClickEvent::default(), win, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::keybindings::TogglePreview, win, cx| {
                this.toggle_preview(&gpui_kit::gpui::ClickEvent::default(), win, cx);
            }))
            .children((!is_home_mode).then_some(title_bar))
            .child(div().flex_1().min_h_0().overflow_hidden().child(main_area))
            .children((!self.onboarding_open && !is_home_mode).then_some(status_bar))
            .children(app_menu)
            .children(project_switcher)
            .children(explorer_context_menu)
            .children(palette)
            .children(branch_switcher)
            .children(workspace_trust_modal)
            .children(settings_modal)
            .children(font_picker_modal)
            .children(image_lightbox_modal);
        if let Some(ref ui_font) = self.config.general.ui_font_family {
            root = root.font_family(ui_font.clone());
        }
        root
    }
}

