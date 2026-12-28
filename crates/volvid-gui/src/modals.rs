use std::time::Instant;

use gpui::{AnyElement, Context, SharedString, Stateful, Window, div, prelude::*, px};

use crate::app::VolvidApp;
use crate::theme::{self, ButtonKind, Palette};

pub fn render(
    app: &mut VolvidApp,
    window: &mut Window,
    cx: &mut Context<VolvidApp>,
    p: &Palette,
) -> Vec<AnyElement> {
    let mut overlays = Vec::new();
    if app.controller.state.search_modal {
        overlays.push(search(app, window, cx, p));
    }
    if app.controller.state.update_modal {
        overlays.push(update(app, window, cx, p));
    }
    if app.controller.state.mixed_choice.is_some() {
        overlays.push(mixed(app, window, cx, p));
    }
    if app.controller.state.clear_history_modal {
        overlays.push(clear_history(app, window, cx, p));
    }
    overlays
}

fn overlay(content: impl IntoElement, p: &Palette) -> AnyElement {
    div()
        .absolute()
        .top(px(0.))
        .left(px(0.))
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(p.overlay.opacity(0.72))
        .occlude()
        .child(content)
        .into_any_element()
}

fn modal_shell(p: &Palette, width: f32) -> gpui::Div {
    div()
        .w(px(width))
        .max_w(px(720.))
        .p_6()
        .rounded_xl()
        .bg(p.card)
        .border_1()
        .border_color(p.border)
        .shadow_xl()
        .flex()
        .flex_col()
        .gap_4()
}

fn modal_header(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    icon: &'static str,
    color: gpui::Hsla,
    p: &Palette,
) -> gpui::Div {
    let subtitle = subtitle.into();
    let mut text = div()
        .flex()
        .flex_col()
        .gap_1()
        .flex_1()
        .min_w(px(0.))
        .child(
            div()
                .text_size(px(20.))
                .line_height(px(26.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(p.text)
                .child(title.into()),
        );
    if !subtitle.is_empty() {
        text = text.child(
            div()
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(p.muted)
                .child(subtitle),
        );
    } else {
        // Keep a single-line title vertically centred against the icon tile.
        text = text.h(px(44.)).justify_center();
    }
    div()
        .flex()
        .flex_1()
        .min_w(px(0.))
        .items_start()
        .gap_3()
        .child(
            div()
                .size(px(44.))
                .flex_none()
                .rounded_lg()
                .bg(color.opacity(0.12))
                .border_1()
                .border_color(color.opacity(0.26))
                .flex()
                .items_center()
                .justify_center()
                .child(theme::icon(icon, 21., color)),
        )
        .child(text)
}

fn close_button(
    id: &'static str,
    cx: &mut Context<VolvidApp>,
    p: &Palette,
    on_close: fn(&mut VolvidApp),
) -> impl IntoElement {
    theme::icon_button(id, "icons/close.svg", ButtonKind::Ghost, p).on_click(cx.listener(
        move |this, _, _, cx| {
            on_close(this);
            cx.notify();
        },
    ))
}

fn search(
    app: &mut VolvidApp,
    window: &mut Window,
    cx: &mut Context<VolvidApp>,
    p: &Palette,
) -> AnyElement {
    let s = app.s();
    let field = app.search_field(window, cx, p);
    let results: Vec<_> = app.controller.state.search_results.clone();
    let loading = app.controller.state.search_loading;
    let error = app.controller.state.search_error.clone();
    let has_error = error.is_some();

    let mut body = modal_shell(p, 640.)
        .child(
            div()
                .flex()
                .items_start()
                .gap_2()
                .child(modal_header(
                    s.search_title,
                    s.search_prompt,
                    "icons/search.svg",
                    p.accent,
                    p,
                ))
                .child(close_button("search-close", cx, p, |app| {
                    app.controller.state.search_modal = false;
                })),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().flex_1().min_w(px(0.)).child(field))
                .child(
                    theme::button_with_icon(
                        "search-run",
                        "icons/search.svg",
                        s.search_youtube,
                        ButtonKind::Primary,
                        true,
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sync_search(cx);
                        this.controller.search();
                        cx.notify();
                    })),
                ),
        );
    if loading {
        body = body.child(theme::loading(s.searching, p));
    }
    if let Some(error) = error {
        body = body.child(theme::notice("icons/alert.svg", error, p.danger));
    }
    let mut list = div()
        .id("search-results")
        .max_h(px(320.))
        .overflow_y_scroll()
        .scrollbar_width(px(8.))
        .flex()
        .flex_col()
        .gap_2();
    if results.is_empty() && !loading && !has_error {
        list = list.child(theme::empty_state("icons/search.svg", s.no_results, "", p));
    } else {
        for (index, result) in results.iter().enumerate() {
            let title = result.title.clone();
            let duration = volvid_core::format_duration(result.duration);
            list = list.child(
                div()
                    .id(("search-result", index))
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded_lg()
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .cursor_pointer()
                    .hover(|this| this.bg(p.card_hover).border_color(p.accent.opacity(0.5)))
                    .child(theme::icon_tile("icons/play.svg", p.accent))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(px(13.5))
                            .text_color(p.text)
                            .child(title),
                    )
                    .child(theme::badge(duration, p.muted))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.controller.select_search_result(index);
                        cx.notify();
                    })),
            );
        }
    }
    body = body.child(list).child(div().flex().justify_end().child(
        theme::button("search-cancel", s.close, ButtonKind::Ghost, true, p).on_click(cx.listener(
            |this, _, _, cx| {
                this.controller.state.search_modal = false;
                cx.notify();
            },
        )),
    ));
    overlay(body, p)
}

fn update(
    app: &mut VolvidApp,
    _window: &mut Window,
    cx: &mut Context<VolvidApp>,
    p: &Palette,
) -> AnyElement {
    let s = app.s();
    let Some(update) = app.controller.state.update.clone() else {
        app.controller.state.update_modal = false;
        return div().into_any_element();
    };
    let pending = app.controller.state.restart_pending;
    let restarting = app.controller.state.restarting;
    let updating = app.controller.state.updating;
    let pending_jobs = app.controller.state.pending_jobs();
    let progress = app.controller.state.update_progress.clone();
    let install_error = app.controller.state.update_install_error.clone();

    let mut body = modal_shell(p, 540.).child(
        div()
            .flex()
            .items_start()
            .gap_2()
            .child(modal_header(
                if pending {
                    s.update_installed
                } else {
                    s.update_available
                },
                format!(
                    "{} {} → {}",
                    s.current_version,
                    app.controller.app_version(),
                    update.latest
                ),
                "icons/refresh.svg",
                if pending { p.success } else { p.warning },
                p,
            ))
            .child(close_button("update-close", cx, p, |app| {
                if app.controller.state.restart_pending {
                    app.controller.postpone_restart();
                } else {
                    app.controller.state.update_modal = false;
                }
            })),
    );

    if pending {
        if restarting {
            body = body.child(theme::loading(s.restarting, p));
        } else if pending_jobs > 0 {
            body = body.child(theme::notice(
                "icons/info.svg",
                s.restart_wait_jobs,
                p.warning,
            ));
        } else {
            let remaining = app
                .controller
                .state
                .restart_at
                .map(|at| at.saturating_duration_since(Instant::now()))
                .unwrap_or_default();
            let seconds = remaining.as_secs().max(1);
            body = body
                .child(theme::body(
                    s.restart_countdown.replace("%d", &seconds.to_string()),
                    p,
                ))
                .child(theme::progress_bar(
                    p,
                    1.0 - (remaining.as_secs_f32() / 2.0).clamp(0.0, 1.0),
                    6.,
                ));
        }
        let can_restart = !restarting && pending_jobs == 0;
        body = body.child(
            div()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap_2()
                .child(
                    theme::button_with_icon(
                        "update-restart",
                        "icons/refresh.svg",
                        s.restart_now,
                        ButtonKind::Primary,
                        can_restart,
                        p,
                    )
                    .when(can_restart, |this| {
                        this.on_click(cx.listener(|this, _, _, cx| {
                            this.controller.restart_now();
                            cx.notify();
                        }))
                    }),
                )
                .child(
                    theme::button("update-later", s.later, ButtonKind::Secondary, true, p)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.controller.postpone_restart();
                            cx.notify();
                        })),
                ),
        );
    } else if updating {
        body = body.child(theme::loading(s.updating, p));
        if let Some(progress) = progress {
            body = body
                .child(theme::progress_bar(p, (progress.pct / 100.0) as f32, 8.))
                .child(theme::meta(
                    format!(
                        "{:.1}%  ·  {}",
                        progress.pct,
                        volvid_i18n::format_bytes(progress.done_b, app.controller.state.locale)
                    ),
                    p,
                ));
        }
        body = body.child(
            theme::button("update-cancel", s.cancel, ButtonKind::Secondary, true, p).on_click(
                cx.listener(|this, _, _, cx| {
                    this.controller.cancel_update();
                    cx.notify();
                }),
            ),
        );
    } else {
        if let Some(error) = install_error {
            body = body.child(theme::notice("icons/alert.svg", error, p.danger));
        }
        let install_label = if app.controller.state.update_install_error.is_some() {
            s.retry
        } else {
            s.install_update
        };
        body = body.child(
            div()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap_2()
                .child(
                    theme::button_with_icon(
                        "update-install",
                        "icons/download.svg",
                        install_label,
                        ButtonKind::Primary,
                        true,
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.controller.apply_update();
                        cx.notify();
                    })),
                )
                .child(
                    theme::button("update-later", s.later, ButtonKind::Secondary, true, p)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.controller.state.update_modal = false;
                            cx.notify();
                        })),
                ),
        );
    }
    overlay(body, p)
}

fn choice_card(
    id: &'static str,
    icon_path: &'static str,
    title: &'static str,
    p: &Palette,
) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_1()
        .min_w(px(180.))
        .flex()
        .items_center()
        .gap_3()
        .p_4()
        .rounded_lg()
        .bg(p.card_alt)
        .border_1()
        .border_color(p.border)
        .cursor_pointer()
        .hover(|this| this.bg(p.card_hover).border_color(p.accent.opacity(0.55)))
        .child(theme::icon_tile(icon_path, p.accent))
        .child(
            div()
                .flex_1()
                .text_size(px(14.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(p.text)
                .child(title),
        )
}

fn mixed(
    app: &mut VolvidApp,
    _window: &mut Window,
    cx: &mut Context<VolvidApp>,
    p: &Palette,
) -> AnyElement {
    let s = app.s();
    let Some(choice) = app.controller.state.mixed_choice.clone() else {
        return div().into_any_element();
    };
    let body = modal_shell(p, 520.)
        .child(
            div()
                .flex()
                .items_start()
                .gap_2()
                .child(modal_header(
                    s.mixed_title,
                    s.mixed_hint,
                    "icons/queue.svg",
                    p.accent,
                    p,
                ))
                .child(close_button("mixed-close", cx, p, |app| {
                    app.controller.state.mixed_choice = None;
                })),
        )
        .child(
            div()
                .p_3()
                .rounded_lg()
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border)
                .truncate()
                .text_size(px(12.))
                .text_color(p.muted)
                .child(choice.url),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_3()
                .child(
                    choice_card("mixed-video", "icons/film.svg", s.video_only, p).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.controller.choose_mixed(true);
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    choice_card("mixed-playlist", "icons/queue.svg", s.full_playlist, p).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.controller.choose_mixed(false);
                            cx.notify();
                        }),
                    ),
                ),
        );
    overlay(body, p)
}

fn clear_history(
    app: &mut VolvidApp,
    _window: &mut Window,
    cx: &mut Context<VolvidApp>,
    p: &Palette,
) -> AnyElement {
    let s = app.s();
    let body = modal_shell(p, 480.)
        .child(
            div()
                .flex()
                .items_start()
                .gap_2()
                .child(modal_header(
                    s.clear_history_title,
                    "",
                    "icons/trash.svg",
                    p.danger,
                    p,
                ))
                .child(close_button("clear-history-close", cx, p, |app| {
                    app.controller.state.clear_history_modal = false;
                })),
        )
        .child(theme::muted(s.clear_history_warning, p))
        .child(
            div()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap_2()
                .child(
                    theme::button(
                        "clear-history-cancel",
                        s.cancel,
                        ButtonKind::Secondary,
                        true,
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.controller.state.clear_history_modal = false;
                        cx.notify();
                    })),
                )
                .child(
                    theme::button_with_icon(
                        "clear-history-confirm",
                        "icons/trash.svg",
                        s.clear_history,
                        ButtonKind::Danger,
                        true,
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.controller.clear_history();
                        cx.notify();
                    })),
                ),
        );
    overlay(body, p)
}
