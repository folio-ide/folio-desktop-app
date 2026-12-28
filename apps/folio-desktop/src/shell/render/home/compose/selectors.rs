use super::super::super::*;
use crate::icons::acp_agent_icon_element;
use folio_agent::infrastructure::threads::ThreadKind;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::Disableable as _;
use gpui_kit::component::Icon;
use gpui_kit::component::list::ListItem;
use gpui_kit::gpui::{AnyElement, MouseButton, deferred};

impl FolioShell {
    pub(super) fn render_home_agent_selector(
        &self,
        active_kind: &ThreadKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let active_label: SharedString = match active_kind {
            ThreadKind::FolioAgent => "Folio AI".to_owned(),
            ThreadKind::AcpAgent { name, .. } | ThreadKind::ExternalAgent { name, .. } => {
                name.clone()
            }
            ThreadKind::Terminal => "Terminal".to_owned(),
        }
        .into();
        let active_icon = render_agent_kind_icon(active_kind, 15.0, cx);
        let options = self.collect_available_agent_options();

        let popover = crate::shell::render::home::motion::presence_progress(
            "home-agent-picker-presence",
            self.home_agent_picker_open,
            window,
            cx,
        )
        .map(|progress| {
            deferred(
                div()
                    .id("home-agent-picker-popover")
                    .absolute()
                    .bottom_full()
                    .left_0()
                    .mb(px(4.0 + (1.0 - progress) * 4.0))
                    .opacity(progress)
                    .min_w(px(240.0))
                    .max_w(px(420.0))
                    .rounded(cx.theme().radius_lg)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().popover)
                    .p_1p5()
                    .shadow_lg()
                    .v_flex()
                    .gap_0p5()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .children(options.into_iter().enumerate().map(|(ix, opt)| {
                        let active = *active_kind == opt.kind;
                        let icon = render_agent_kind_icon(&opt.kind, 15.0, cx);
                        let kind = opt.kind;
                        ListItem::new(("home-agent-opt", ix))
                            .rounded(cx.theme().radius)
                            .selected(active)
                            .on_click(cx.listener(move |this, _, win, cx| {
                                this.start_new_agent_thread_kind(&kind, win, cx);
                                this.home_agent_picker_open = false;
                                this.agent_panel.model_picker_open = false;
                                cx.notify();
                            }))
                            .child(render_popover_check_row(
                                icon,
                                opt.label.into(),
                                Some(opt.badge.into()),
                                active,
                                cx,
                            ))
                    })),
            )
            .with_priority(2)
        });

        div()
            .relative()
            .h_flex()
            .items_center()
            .gap_1()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(active_icon)
            .child(
                Button::new("home-agent-selector-btn")
                    .ghost()
                    .xsmall()
                    .label(format!("{active_label} ▾"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.home_agent_picker_open = !this.home_agent_picker_open;
                        this.home_project_picker_open = false;
                        this.home_branch_picker_open = false;
                        this.agent_panel.model_picker_open = false;
                        this.agent_panel.mode_picker_open = false;
                        cx.notify();
                    })),
            )
            .children(popover)
    }

    pub(super) fn render_home_project_selector(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let no_project_label = self.t(&LocalizedMessage::new(keys::HOME_COMPOSE_NO_PROJECT));
        let project_label: SharedString = self
            .home_selected_project
            .as_ref()
            .and_then(|p| p.file_name())
            .map_or_else(
                || no_project_label.to_string(),
                |n| n.to_string_lossy().into_owned(),
            )
            .into();

        let popover = self.render_home_project_popover(window, cx);

        div()
            .relative()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                Button::new("home-project-selector-btn")
                    .ghost()
                    .xsmall()
                    .icon(IconName::FolderOpen)
                    .label(format!("{project_label} ▾"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.home_project_picker_open = !this.home_project_picker_open;
                        this.home_agent_picker_open = false;
                        this.home_branch_picker_open = false;
                        this.agent_panel.model_picker_open = false;
                        this.agent_panel.mode_picker_open = false;
                        cx.notify();
                    })),
            )
            .children(popover)
    }

    fn render_home_project_popover(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let recents = self.config.general.recent_workspaces.clone();
        let active_proj = self.home_selected_project.clone();

        crate::shell::render::home::motion::presence_progress(
            "home-project-picker-presence",
            self.home_project_picker_open,
            window,
            cx,
        )
        .map(|progress| {
            deferred(
                div()
                    .id("home-project-picker-popover")
                    .absolute()
                    .bottom_full()
                    .left_0()
                    .mb(px(4.0 + (1.0 - progress) * 4.0))
                    .opacity(progress)
                    .min_w(px(260.0))
                    .max_w(px(440.0))
                    .rounded(cx.theme().radius_lg)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().popover)
                    .p_1p5()
                    .shadow_lg()
                    .v_flex()
                    .gap_0p5()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .children(recents.into_iter().enumerate().map(|(ix, path)| {
                        let is_sel = active_proj.as_ref() == Some(&path);
                        let name = path.file_name().map_or_else(
                            || path.to_string_lossy().into_owned(),
                            |n| n.to_string_lossy().into_owned(),
                        );
                        let compliant =
                            folio_agent::application::migration::inspect_workspace_structure(&path)
                                .is_folio_compliant;
                        let badge_label = if compliant {
                            self.t(&LocalizedMessage::new(
                                keys::HOME_PROJECTS_STATUS_COMPLIANT,
                            ))
                        } else {
                            self.t(&LocalizedMessage::new(
                                keys::HOME_PROJECTS_STATUS_NEEDS_ADAPTATION,
                            ))
                        };
                        ListItem::new(("home-proj-opt", ix))
                            .rounded(cx.theme().radius)
                            .selected(is_sel)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_home_project(Some(path.clone()), cx);
                            }))
                            .child(render_popover_check_row(
                                Icon::new(IconName::FolderOpen).xsmall().into_any_element(),
                                name.into(),
                                Some(badge_label),
                                is_sel,
                                cx,
                            ))
                    }))
                    .child(div().my_0p5().h(px(1.0)).bg(cx.theme().border))
                    .child(
                        render_project_action_row(
                            "home-proj-new",
                            IconName::Plus,
                            self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TITLE)),
                            false,
                        )
                        .on_click(cx.listener(|this, ev, win, cx| {
                            this.home_project_picker_open = false;
                            this.open_new_project_modal(ev, win, cx);
                        })),
                    )
                    .child(
                        render_project_action_row(
                            "home-proj-open-folder",
                            IconName::FolderOpen,
                            self.t(&LocalizedMessage::new(keys::HOME_QUICK_OPEN_FOLDER)),
                            false,
                        )
                        .on_click(cx.listener(|this, ev, win, cx| {
                            this.home_project_picker_open = false;
                            this.prompt_open_folder(ev, win, cx);
                        })),
                    )
                    .child(
                        render_project_action_row(
                            "home-proj-import-folder",
                            IconName::Folder,
                            self.t(&LocalizedMessage::new(keys::HOME_PROJECTS_IMPORT_FOLDER)),
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.home_project_picker_open = false;
                            this.open_convert_folder_view(cx);
                        })),
                    )
                    .child(
                        render_project_action_row(
                            "home-proj-none",
                            IconName::Close,
                            self.t(&LocalizedMessage::new(keys::HOME_COMPOSE_NO_PROJECT)),
                            active_proj.is_none(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.select_home_project(None, cx);
                        })),
                    ),
            )
            .with_priority(2)
        })
    }

    pub(super) fn render_home_branch_selector(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let no_project_label = self.t(&LocalizedMessage::new(keys::HOME_COMPOSE_NO_PROJECT));
        let project_name: SharedString = self
            .home_selected_project
            .as_ref()
            .and_then(|p| p.file_name())
            .map_or_else(
                || no_project_label.to_string(),
                |n| n.to_string_lossy().into_owned(),
            )
            .into();
        let has_branches =
            self.home_selected_project.is_some() && !self.home_project_branches.is_empty();
        let current_branch: String = if has_branches {
            self.home_project_branches
                .iter()
                .find(|b| b.is_current)
                .map_or_else(|| "main".to_owned(), |b| b.name.clone())
        } else {
            self.t(&LocalizedMessage::new(keys::HOME_COMPOSE_NO_BRANCH))
                .to_string()
        };
        let popover = self.render_home_branch_popover(has_branches, project_name, window, cx);

        div()
            .relative()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                Button::new("home-branch-selector-btn")
                    .ghost()
                    .xsmall()
                    .icon(LucideIcon::GitBranch)
                    .label(if has_branches {
                        format!("{current_branch} ▾")
                    } else {
                        current_branch
                    })
                    .disabled(!has_branches)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.home_branch_picker_open = !this.home_branch_picker_open;
                        this.home_agent_picker_open = false;
                        this.home_project_picker_open = false;
                        this.agent_panel.model_picker_open = false;
                        this.agent_panel.mode_picker_open = false;
                        cx.notify();
                    })),
            )
            .children(popover)
    }

    fn render_home_branch_popover(
        &self,
        has_branches: bool,
        project_name: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        crate::shell::render::home::motion::presence_progress(
            "home-branch-picker-presence",
            self.home_branch_picker_open && has_branches,
            window,
            cx,
        )
        .map(|progress| {
            let branches = self.home_project_branches.clone();
            deferred(
                div()
                    .id("home-branch-picker-popover")
                    .absolute()
                    .bottom_full()
                    .left_0()
                    .mb(px(4.0 + (1.0 - progress) * 4.0))
                    .opacity(progress)
                    .min_w(px(240.0))
                    .max_w(px(420.0))
                    .rounded(cx.theme().radius_lg)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().popover)
                    .p_1p5()
                    .shadow_lg()
                    .v_flex()
                    .gap_0p5()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .h_flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .child(Icon::new(IconName::FolderOpen).xsmall()),
                            )
                            .child(div().flex_1().min_w_0().truncate().child(project_name)),
                    )
                    .children(branches.into_iter().enumerate().map(|(ix, branch)| {
                        let bname = branch.name.clone();
                        ListItem::new(("home-branch-opt", ix))
                            .rounded(cx.theme().radius)
                            .selected(branch.is_current)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.checkout_home_project_branch(&bname, cx);
                            }))
                            .child(render_popover_check_row(
                                Icon::new(LucideIcon::GitBranch).xsmall().into_any_element(),
                                branch.name.into(),
                                None,
                                branch.is_current,
                                cx,
                            ))
                    })),
            )
            .with_priority(2)
        })
    }
}

fn render_popover_check_row(
    icon: AnyElement,
    label: SharedString,
    badge: Option<SharedString>,
    selected: bool,
    cx: &App,
) -> AnyElement {
    div()
        .w_full()
        .h_flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .h_flex()
                .items_center()
                .gap_2()
                .child(div().flex_shrink_0().child(icon))
                .child(div().min_w_0().truncate().child(label))
                .when_some(badge, |el, badge_text| {
                    el.child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(badge_text),
                    )
                }),
        )
        .when(selected, |el| {
            el.child(
                div()
                    .flex_shrink_0()
                    .child(Icon::new(IconName::Check).xsmall()),
            )
        })
        .into_any_element()
}

fn render_project_action_row(
    id: &'static str,
    icon: IconName,
    label: impl Into<SharedString>,
    selected: bool,
) -> ListItem {
    ListItem::new(id)
        .rounded(px(6.0))
        .selected(selected)
        .child(
            div()
                .w_full()
                .min_w_0()
                .h_flex()
                .items_center()
                .gap_2()
                .child(div().flex_shrink_0().child(Icon::new(icon).xsmall()))
                .child(div().flex_1().min_w_0().truncate().child(label.into())),
        )
}

pub(in crate::shell::render::home) fn render_agent_kind_icon(kind: &ThreadKind, size_px: f32, cx: &App) -> AnyElement {
    match kind {
        ThreadKind::AcpAgent { id, .. } => acp_agent_icon_element(id, size_px, cx),
        ThreadKind::FolioAgent => Icon::new(LucideIcon::Bot)
            .xsmall()
            .text_color(cx.theme().muted_foreground)
            .into_any_element(),
        ThreadKind::ExternalAgent { .. } | ThreadKind::Terminal => Icon::new(LucideIcon::Terminal)
            .xsmall()
            .text_color(cx.theme().muted_foreground)
            .into_any_element(),
    }
}
