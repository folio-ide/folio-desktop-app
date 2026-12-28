use super::super::super::*;
use crate::shell::render::home::motion;
use folio_agent::application::migration::{FolderEntryKind, FolderScanReport};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::Icon;
use gpui_kit::component::alert::Alert;
use gpui_kit::gpui::{FontWeight, IntoElement, px};
use crate::shell::FolioShell;

impl FolioShell {
    pub(super) fn render_scan_summary_panel(
        &self,
        scan: Option<&FolderScanReport>,
        window: &mut Window,
        cx: &mut gpui_kit::gpui::App,
    ) -> impl IntoElement + use<> {
        let total_files = scan.map_or(0, |s| s.total_files);
        let unsupported_count = scan.map_or(0, |s| s.unsupported_files.len());
        let files_count_label = self.t(
            &LocalizedMessage::new(keys::CONVERT_SCAN_FILES_COUNT)
                .with_arg("count", total_files.to_string()),
        );
        let unsupported_reveal = motion::reveal_presence(
            "convert-unsupported-reveal",
            unsupported_count > 0,
            |_cx| {
                let msg = self.t(
                    &LocalizedMessage::new(keys::CONVERT_UNSUPPORTED_DESC)
                        .with_arg("count", unsupported_count.to_string()),
                );
                Alert::info("convert-unsupported-alert", msg)
                    .title(self.t(&LocalizedMessage::new(keys::CONVERT_UNSUPPORTED_TITLE)))
                    .into_any_element()
            },
            window,
            cx,
        );

        div()
            .w(px(300.0))
            .flex_shrink_0()
            .v_flex()
            .gap_3()
            .child(
                div()
                    .w_full()
                    .v_flex()
                    .gap_2()
                    .p_3()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().secondary)
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(self.t(&LocalizedMessage::new(keys::CONVERT_SCAN_TITLE))),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(files_count_label),
                            ),
                    )
                    .child(if let Some(report) = scan {
                        if report.entries.is_empty() {
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t(&LocalizedMessage::new(keys::CONVERT_SCAN_EMPTY)))
                                .into_any_element()
                        } else {
                            div()
                                .v_flex()
                                .gap_1p5()
                                .children(report.entries.iter().take(12).map(|entry| {
                                    let (icon, meta_text) = match &entry.kind {
                                        FolderEntryKind::Markdown { words } => (
                                            LucideIcon::FileText,
                                            self.t(
                                                &LocalizedMessage::new(keys::CONVERT_SCAN_WORDS)
                                                    .with_arg("count", words.to_string()),
                                            )
                                            .to_string(),
                                        ),
                                        FolderEntryKind::ImageFolder { image_count } => (
                                            LucideIcon::Image,
                                            self.t(
                                                &LocalizedMessage::new(keys::CONVERT_SCAN_IMAGES)
                                                    .with_arg("count", image_count.to_string()),
                                            )
                                            .to_string(),
                                        ),
                                        FolderEntryKind::UnsupportedDoc { .. } => (
                                            LucideIcon::FileCode,
                                            self.t(&LocalizedMessage::new(
                                                keys::CONVERT_SCAN_NOT_CONVERTED,
                                            ))
                                            .to_string(),
                                        ),
                                        FolderEntryKind::OtherFile => {
                                            (LucideIcon::File, String::new())
                                        }
                                    };
                                    div()
                                        .h_flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .h_flex()
                                                .items_center()
                                                .gap_1p5()
                                                .child(
                                                    Icon::new(icon)
                                                        .xsmall()
                                                        .text_color(cx.theme().muted_foreground),
                                                )
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .text_xs()
                                                        .text_color(cx.theme().foreground)
                                                        .child(entry.name.clone()),
                                                ),
                                        )
                                        .when(!meta_text.is_empty(), |el| {
                                            el.child(
                                                div()
                                                    .flex_shrink_0()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(meta_text),
                                            )
                                        })
                                }))
                                .into_any_element()
                        }
                    } else {
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(&LocalizedMessage::new(keys::CONVERT_SCAN_PICK_HINT)))
                            .into_any_element()
                    }),
            )
            .children(unsupported_reveal)
    }
}
