use crate::shell::FolioShell;
use folio_kernel::DocumentId;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _};
use gpui_kit::gpui::{
    Context, FontWeight, InteractiveElement as _, ParentElement as _, Styled as _, Window, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;
use std::path::Path;
use std::time::Instant;

impl FolioShell {
    #[expect(clippy::too_many_lines)]
    pub(crate) fn open_external_conflict_dialog(
        &mut self,
        doc_id: DocumentId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(disk_text) = self.external_conflicts.get(&doc_id).cloned() else {
            return;
        };
        let local_text = self
            .workspace
            .as_ref()
            .and_then(|ws| ws.buffer(&doc_id))
            .map(folio_authoring::workspace::DocumentBuffer::text)
            .unwrap_or_default();

        let shell_entity = cx.entity();
        window.open_dialog(cx, move |dialog, _, cx| {
            let (
                title,
                desc,
                local_title,
                disk_title,
                later_lbl,
                use_disk_lbl,
                use_local_lbl,
            ) = {
                let s = shell_entity.read(cx);
                let fname = Path::new(doc_id.as_str())
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_else(|| doc_id.as_str())
                    .to_owned();
                (
                    s.t(&LocalizedMessage::new(keys::EDITOR_CONFLICT_TITLE)
                        .with_arg("file", fname)),
                    s.t(&LocalizedMessage::new(keys::EDITOR_CONFLICT_DESC)),
                    s.t(&LocalizedMessage::new(keys::EDITOR_CONFLICT_LOCAL_TITLE)),
                    s.t(&LocalizedMessage::new(keys::EDITOR_CONFLICT_DISK_TITLE)),
                    s.t(&LocalizedMessage::new(keys::EDITOR_CONFLICT_DECIDE_LATER)),
                    s.t(&LocalizedMessage::new(keys::EDITOR_CONFLICT_USE_DISK)),
                    s.t(&LocalizedMessage::new(keys::EDITOR_CONFLICT_USE_LOCAL)),
                )
            };

            let local_lines: Vec<String> = local_text.lines().map(str::to_owned).collect();
            let disk_lines: Vec<String> = disk_text.lines().map(str::to_owned).collect();
            let max_lines = local_lines.len().max(disk_lines.len()).min(200);

            let local_col = div()
                .flex_1()
                .min_w_0()
                .v_flex()
                .gap_1p5()
                .p_2p5()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().secondary.opacity(0.4))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().foreground)
                        .child(local_title),
                )
                .child(
                    div()
                        .id("conflict-local-scroll")
                        .max_h(px(220.0))
                        .overflow_y_scrollbar()
                        .v_flex()
                        .gap_0p5()
                        .children((0..max_lines).filter_map(|ix| {
                            let l = local_lines.get(ix)?;
                            let differs = disk_lines.get(ix) != Some(l);
                            Some(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .when(differs, |el| el.bg(cx.theme().success.opacity(0.14)))
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child(format!("{}  {l}", ix + 1)),
                            )
                        })),
                );

            let disk_col = div()
                .flex_1()
                .min_w_0()
                .v_flex()
                .gap_1p5()
                .p_2p5()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().secondary.opacity(0.4))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().foreground)
                        .child(disk_title),
                )
                .child(
                    div()
                        .id("conflict-disk-scroll")
                        .max_h(px(220.0))
                        .overflow_y_scrollbar()
                        .v_flex()
                        .gap_0p5()
                        .children((0..max_lines).filter_map(|ix| {
                            let d = disk_lines.get(ix)?;
                            let differs = local_lines.get(ix) != Some(d);
                            Some(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .when(differs, |el| el.bg(cx.theme().danger.opacity(0.14)))
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child(format!("{}  {d}", ix + 1)),
                            )
                        })),
                );

            let sh_disk = shell_entity.clone();
            let doc_disk = doc_id.clone();
            let disk_apply = disk_text.clone();
            let sh_local = shell_entity.clone();
            let doc_local = doc_id.clone();

            dialog
                .title(title)
                .w(px(640.0))
                .child(
                    div()
                        .v_flex()
                        .gap_3()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(desc),
                        )
                        .child(
                            div()
                                .w_full()
                                .h_flex()
                                .items_start()
                                .gap_3()
                                .child(local_col)
                                .child(disk_col),
                        ),
                )
                .footer(
                    div()
                        .w_full()
                        .h_flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("conflict-decide-later")
                                .ghost()
                                .small()
                                .label(later_lbl)
                                .on_click(|_, win, cx| {
                                    win.close_dialog(cx);
                                }),
                        )
                        .child(
                            Button::new("conflict-use-disk")
                                .outline()
                                .small()
                                .label(use_disk_lbl)
                                .on_click(move |_, win, cx| {
                                    win.close_dialog(cx);
                                    sh_disk.update(cx, |s, cx| {
                                        s.external_conflicts.remove(&doc_disk);
                                        if let Some(ws) = &mut s.workspace {
                                            let _ = ws.reload_buffer_force(&doc_disk);
                                        }
                                        s.syncing_editor = true;
                                        for pe in s.pane_editors.values() {
                                            if pe.doc_id.as_ref() == Some(&doc_disk) {
                                                pe.editor.update(cx, |st, cx| {
                                                    st.set_value(&disk_apply, win, cx);
                                                });
                                            }
                                        }
                                        s.syncing_editor = false;
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new("conflict-use-local")
                                .primary()
                                .small()
                                .label(use_local_lbl)
                                .on_click(move |_, win, cx| {
                                    win.close_dialog(cx);
                                    sh_local.update(cx, |s, cx| {
                                        s.external_conflicts.remove(&doc_local);
                                        if let Some(ws) = &mut s.workspace {
                                            if let Err(err) = ws.save_document(&doc_local) {
                                                s.pending_save_error_toast =
                                                    Some((doc_local.clone(), err.to_string()));
                                            } else {
                                                s.recent_self_saved
                                                    .insert(doc_local.clone(), Instant::now());
                                                s.status_error = None;
                                            }
                                        }
                                        cx.notify();
                                    });
                                }),
                        ),
                )
        });
    }
}
