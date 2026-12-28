use gpui::{Context, SharedString, Window, div, prelude::*, px};
use volvid_app::Route;
use volvid_core::DownloadMode;

use crate::app::VolvidApp;
use crate::format;
use crate::theme::{self, ButtonKind, Palette};

pub fn summary(
    app: &mut VolvidApp,
    _window: &mut Window,
    cx: &mut Context<VolvidApp>,
    p: &Palette,
) -> impl IntoElement {
    let p = *p;
    let s = app.s();
    let locale = app.controller.state.locale;
    let total = app.controller.state.history.len();
    let ok = app
        .controller
        .state
        .history
        .iter()
        .filter(|item| item.ok)
        .count();
    let failed = total.saturating_sub(ok);
    let history: Vec<_> = app
        .controller
        .state
        .history
        .iter()
        .rev()
        .take(50)
        .cloned()
        .collect();

    let clear = theme::button_with_icon(
        "history-clear",
        "icons/trash.svg",
        s.clear_history,
        ButtonKind::Danger,
        total > 0,
        &p,
    )
    .when(total > 0, |this| {
        this.on_click(cx.listener(|this, _, _, cx| {
            this.controller.state.clear_history_modal = true;
            cx.notify();
        }))
    });
    let new_download = theme::button_with_icon(
        "history-new",
        "icons/new-download.svg",
        s.nav_new,
        ButtonKind::Primary,
        true,
        &p,
    )
    .on_click(cx.listener(|this, _, _, cx| {
        this.controller.set_route(Route::Home);
        cx.notify();
    }));

    let mut page = div()
        .id("page-summary")
        .flex()
        .flex_col()
        .gap_4()
        .h_full()
        .overflow_y_scroll()
        .scrollbar_width(px(8.))
        .pb_6()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .justify_end()
                .gap_3()
                .child(
                    theme::page_header(s.history_title, Some(s.session_history.to_owned()), &p)
                        .flex_1()
                        .min_w(px(0.)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(clear)
                        .child(new_download),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_3()
                .child(stat("icons/check.svg", s.completed, ok, p.success, &p))
                .child(stat("icons/alert.svg", s.failed, failed, p.danger, &p))
                .child(stat(
                    "icons/history.svg",
                    s.session_history,
                    total,
                    p.accent,
                    &p,
                )),
        );

    if history.is_empty() {
        page = page.child(theme::card(&p).child(theme::empty_state(
            "icons/history.svg",
            s.no_history,
            "",
            &p,
        )));
        return page;
    }

    let mut list = theme::card(&p).flex().flex_col().gap_0();
    for (index, item) in history.into_iter().enumerate() {
        let color = if item.ok { p.success } else { p.danger };
        let timestamp = format::timestamp(item.timestamp, locale);
        let output = item.output_dir.clone();
        let mode_color = match item.mode {
            DownloadMode::Video => p.accent,
            DownloadMode::Audio => p.selection,
            DownloadMode::Thumbnail => p.warning,
        };
        let mode = match item.mode {
            DownloadMode::Video => s.mode_video,
            DownloadMode::Audio => s.mode_audio,
            DownloadMode::Thumbnail => s.mode_thumbnail,
        };
        if index > 0 {
            list = list.child(theme::divider(&p));
        }
        list = list.child(
            div()
                .id(SharedString::from(format!(
                    "history-row-{}-{index}",
                    item.timestamp
                )))
                .flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .py_3()
                .child(
                    div()
                        .size(px(34.))
                        .flex_none()
                        .rounded_lg()
                        .bg(color.opacity(0.12))
                        .border_1()
                        .border_color(color.opacity(0.28))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(theme::icon(
                            if item.ok {
                                "icons/check.svg"
                            } else {
                                "icons/alert.svg"
                            },
                            16.,
                            color,
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(180.))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(120.))
                                        .truncate()
                                        .text_size(px(14.))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(item.label),
                                )
                                .child(theme::badge(mode, mode_color))
                                .when(item.failed > 0, |this| {
                                    this.child(theme::badge(
                                        volvid_i18n::format_failed_items(item.failed, locale),
                                        p.danger,
                                    ))
                                }),
                        )
                        .when(!item.url.is_empty(), |this| {
                            this.child(
                                div()
                                    .truncate()
                                    .text_size(px(11.5))
                                    .text_color(p.subtle)
                                    .child(item.url.clone()),
                            )
                        })
                        .when(item.items > 1, |this| {
                            this.child(theme::meta(
                                volvid_i18n::format_job_items(item.items, locale),
                                &p,
                            ))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .flex_none()
                        .child(theme::meta(timestamp, &p))
                        .child(
                            theme::button_with_icon(
                                SharedString::from(format!(
                                    "history-open-{}-{index}",
                                    item.timestamp
                                )),
                                "icons/external.svg",
                                s.open_folder,
                                ButtonKind::Ghost,
                                true,
                                &p,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, _| {
                                    this.controller.open_folder(output.clone());
                                },
                            )),
                        ),
                ),
        );
    }
    page = page.child(list);
    if total > 50 {
        page = page.child(theme::meta(
            s.history_showing_last
                .replacen("%d", &50usize.to_string(), 1)
                .replacen("%d", &total.to_string(), 1),
            &p,
        ));
    }
    page
}

fn stat(
    icon_path: &'static str,
    label: &str,
    value: usize,
    color: gpui::Hsla,
    p: &Palette,
) -> impl IntoElement {
    theme::card(p)
        .p_4()
        .flex_1()
        .min_w(px(170.))
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(theme::icon_tile(icon_path, color))
                .child(theme::section_title(label.to_owned(), p)),
        )
        .child(
            div()
                .text_size(px(28.))
                .line_height(px(32.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(color)
                .child(value.to_string()),
        )
}
