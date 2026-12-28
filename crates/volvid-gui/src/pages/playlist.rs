use gpui::{
    AnyElement, Context, MouseDownEvent, MouseMoveEvent, MouseUpEvent, SharedString, Window,
    canvas, div, point, prelude::*, px,
};
use volvid_app::Route;
use volvid_core::format_duration;

use super::components::compact_segment;
use crate::app::VolvidApp;
use crate::theme::{self, ButtonKind, Palette};

pub fn playlist(
    app: &mut VolvidApp,
    window: &mut Window,
    cx: &mut Context<VolvidApp>,
    p: &Palette,
) -> impl IntoElement {
    let p = *p;
    let s = app.s();
    let locale = app.controller.state.locale;
    let range_error = app.controller.state.range_error.clone();

    let back = |cx: &mut Context<VolvidApp>| {
        theme::button_with_icon(
            "playlist-back",
            "icons/arrow-left.svg",
            s.back,
            ButtonKind::Secondary,
            true,
            &p,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.controller.set_route(Route::Home);
            cx.notify();
        }))
    };

    if app.controller.state.playlist_loading {
        return div()
            .id("page-playlist")
            .size_full()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(back(cx))
                    .child(theme::page_title(s.playlist_title, &p)),
            )
            .child(theme::card(&p).child(theme::empty_state(
                "icons/queue.svg",
                s.loading_playlist,
                "",
                &p,
            )));
    }
    if app.controller.state.playlist.is_none() {
        return div()
            .id("page-playlist")
            .size_full()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(back(cx))
                    .child(theme::page_title(s.playlist_title, &p)),
            )
            .child(theme::card(&p).child(theme::empty_state(
                "icons/queue.svg",
                s.playlist_empty,
                "",
                &p,
            )));
    }

    let title = app.controller.state.localize_playlist_title();
    if app.controller.state.playlist_scroll_reset {
        app.playlist_scroll
            .0
            .borrow()
            .base_handle
            .set_offset(point(px(0.), px(0.)));
        app.controller.state.playlist_scroll_reset = false;
    }
    app.controller.state.refresh_playlist_filter();
    let filtered = app.controller.state.playlist_filtered.clone();
    let total_all = app.controller.state.playlist_entries().len();
    let total = filtered.len();
    let selected = app.controller.state.selected_entries.len();
    let workers = app.controller.state.draft.workers;
    let filter = app.filter_field(window, cx, &p);
    let range = app.range_field(window, cx, &p);
    let selected_label = s
        .selected_count
        .replacen("%d", &selected.to_string(), 1)
        .replacen("%d", &total_all.to_string(), 1);

    let workers_row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(theme::icon("icons/workers.svg", 16., p.muted))
                .child(theme::section_title(s.workers, &p)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .children((1..=8).map(|count| {
                    compact_segment(
                        SharedString::from(format!("workers-{count}")),
                        count.to_string(),
                        workers == count,
                        &p,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.controller.set_playlist_workers(count);
                        cx.notify();
                    }))
                })),
        );

    let scroll_handle = app.playlist_scroll.clone();
    let list = gpui::uniform_list(
        "playlist-rows",
        total,
        cx.processor(|this, range, _window, cx| {
            let entries: Vec<volvid_core::PlaylistEntry> =
                this.controller.state.playlist_entries().to_vec();
            let filtered = this.controller.state.playlist_filtered.clone();
            let selected = this.controller.state.selected_entries.clone();
            let p = this.palette(_window.appearance());
            let mut rows = Vec::new();
            for index in range {
                let Some(entry_index) = filtered.get(index).copied() else {
                    continue;
                };
                let entry: volvid_core::PlaylistEntry = match entries.get(entry_index).cloned() {
                    Some(entry) => entry,
                    None => continue,
                };
                let checked = selected.contains(&entry.index);
                rows.push(
                    div()
                        .id(("playlist-row", entry.index))
                        .h(px(44.))
                        .w_full()
                        .px_2()
                        // Keep the duration clear of the overlay scrollbar.
                        .pr_4()
                        .flex()
                        .items_center()
                        .gap_3()
                        .rounded_lg()
                        .bg(if checked {
                            p.accent.opacity(0.1)
                        } else {
                            p.card
                        })
                        .hover(|this| this.bg(p.card_hover))
                        .cursor_pointer()
                        .child(
                            div()
                                .size(px(18.))
                                .flex_none()
                                .rounded_md()
                                .border_1()
                                .border_color(if checked { p.accent } else { p.border })
                                .bg(if checked { p.accent } else { p.card })
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(checked, |this| {
                                    this.child(theme::icon("icons/check.svg", 12., p.on_accent))
                                }),
                        )
                        .child(
                            div()
                                .w(px(36.))
                                .text_size(px(11.5))
                                .text_color(if checked { p.accent } else { p.subtle })
                                .child(format!("{:>3}", entry.index)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .truncate()
                                .text_size(px(13.5))
                                .text_color(p.text)
                                .child(entry.title),
                        )
                        .child(theme::meta(format_duration(entry.duration), &p))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.controller.toggle_playlist(entry.index);
                            cx.notify();
                        })),
                );
            }
            rows
        }),
    )
    .track_scroll(&scroll_handle)
    .flex_1()
    .h_full();

    let scrollbar = playlist_scrollbar(app, &p, cx);
    let list_area = div()
        .relative()
        .flex_1()
        .min_h(px(0.))
        .child(list)
        .child(scrollbar);

    let meta_line = if total == total_all {
        format!(
            "{}  ·  {}",
            volvid_i18n::format_videos(total_all, locale),
            selected_label
        )
    } else {
        format!(
            "{}  ·  {} / {}  ·  {}",
            volvid_i18n::format_videos(total_all, locale),
            total,
            total_all,
            selected_label
        )
    };

    let select_all = theme::button_with_icon(
        "playlist-all",
        "icons/check.svg",
        s.select_all,
        ButtonKind::Secondary,
        total > 0,
        &p,
    )
    .when(total > 0, |this| {
        this.on_click(cx.listener(|this, _, _, cx| {
            this.controller.select_all_playlist();
            cx.notify();
        }))
    });
    let clear = theme::button(
        "playlist-none",
        s.select_none,
        ButtonKind::Ghost,
        selected > 0,
        &p,
    )
    .when(selected > 0, |this| {
        this.on_click(cx.listener(|this, _, _, cx| {
            this.controller.clear_playlist();
            cx.notify();
        }))
    });
    let apply_range = theme::button_with_icon(
        "playlist-range",
        "icons/scissors.svg",
        s.apply_range,
        ButtonKind::Soft,
        total > 0,
        &p,
    )
    .when(total > 0, |this| {
        this.on_click(cx.listener(|this, _, _, cx| {
            this.sync_range(cx);
            this.controller.apply_playlist_range();
            cx.notify();
        }))
    });

    let mut toolbar = theme::card(&p)
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(div().flex_1().min_w(px(220.)).child(filter))
                .child(select_all)
                .child(clear)
                .child(div().w(px(136.)).child(range))
                .child(apply_range),
        )
        .child(theme::divider(&p))
        .child(workers_row);
    if let Some(error) = range_error {
        toolbar = toolbar.child(theme::notice("icons/alert.svg", error, p.warning));
    }

    div()
        .id("page-playlist")
        .size_full()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .flex()
                .items_start()
                .gap_3()
                .child(back(cx))
                .child(theme::icon_tile("icons/queue.svg", p.accent))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(theme::page_title(
                            if title.is_empty() {
                                s.playlist_title.to_owned()
                            } else {
                                title.clone()
                            },
                            &p,
                        ))
                        .child(theme::meta(meta_line, &p)),
                ),
        )
        .child(toolbar)
        .child(
            theme::card(&p)
                .flex()
                .flex_col()
                .gap_0()
                .flex_1()
                .min_h(px(0.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_2()
                        .pb_2()
                        // Align with the row gutter reserved for the scrollbar.
                        .pr_4()
                        .text_size(px(11.5))
                        .text_color(p.subtle)
                        .child(div().w(px(18.)))
                        .child(div().w(px(36.)).child("#"))
                        .child(div().flex_1().child(s.table_name))
                        .child(s.table_duration),
                )
                .child(theme::divider(&p))
                .child(div().h(px(8.)))
                .child(list_area),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .when(selected == 0, |this| {
                    this.child(theme::meta(s.no_selection, &p).text_color(p.warning))
                })
                .when(selected > 0, |this| {
                    this.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(theme::icon("icons/check.svg", 15., p.accent))
                            .child(theme::meta(selected_label, &p)),
                    )
                })
                .child(div().flex_1())
                .child(
                    theme::button(
                        "playlist-continue",
                        s.continue_label,
                        ButtonKind::Primary,
                        selected > 0,
                        &p,
                    )
                    .when(selected > 0, |this| {
                        this.on_click(cx.listener(|this, _, _, cx| {
                            if !this.controller.state.selected_entries.is_empty() {
                                this.controller.continue_playlist();
                            }
                            cx.notify();
                        }))
                    }),
                ),
        )
}

fn playlist_scrollbar(app: &mut VolvidApp, p: &Palette, cx: &mut Context<VolvidApp>) -> AnyElement {
    let (viewport, offset, content_height) = {
        let state = app.playlist_scroll.0.borrow();
        (
            state.base_handle.bounds().size.height,
            state.base_handle.offset().y,
            state
                .last_item_size
                .map(|size| size.contents.height)
                .unwrap_or(px(0.)),
        )
    };
    if viewport <= px(0.) || content_height <= viewport + px(1.) {
        return div().into_any_element();
    }

    let thumb_height = (viewport * (viewport / content_height)).clamp(px(28.), viewport);
    let max_scroll = content_height - viewport;
    let top = (-offset / max_scroll).clamp(0., 1.) * (viewport - thumb_height);
    let scroll_handle = app.playlist_scroll.0.borrow().base_handle.clone();
    let entity = cx.entity();

    div()
        .absolute()
        .top(px(4.))
        .bottom(px(4.))
        // Sit in the card's right padding so the track never covers a row,
        // with the text gutter keeping a visible gap from the thumb.
        .right(px(-10.))
        .w(px(8.))
        .rounded_full()
        .bg(p.track.opacity(0.7))
        .child(
            div()
                .id("playlist-scrollbar")
                .absolute()
                .top(top)
                .right(px(0.))
                .w(px(8.))
                .h(thumb_height)
                .rounded_full()
                .bg(p.accent.opacity(0.65))
                .hover(|this| this.bg(p.accent))
                .child(
                    canvas(
                        |_, _, _| (),
                        move |thumb_bounds, _, window, _| {
                            window.on_mouse_event({
                                let entity = entity.clone();
                                move |ev: &MouseDownEvent, _, _, cx| {
                                    if !thumb_bounds.contains(&ev.position) {
                                        return;
                                    }
                                    entity.update(cx, |this, _| {
                                        this.playlist_drag = Some(point(
                                            ev.position.x - thumb_bounds.origin.x,
                                            ev.position.y - thumb_bounds.origin.y,
                                        ));
                                    });
                                }
                            });
                            window.on_mouse_event({
                                let entity = entity.clone();
                                move |_: &MouseUpEvent, _, _, cx| {
                                    entity.update(cx, |this, _| this.playlist_drag = None);
                                    cx.notify(entity.entity_id());
                                }
                            });
                            window.on_mouse_event(move |ev: &MouseMoveEvent, _, _, cx| {
                                if !ev.dragging() {
                                    return;
                                }
                                let Some(drag) = entity.read(cx).playlist_drag else {
                                    return;
                                };
                                let list_top = thumb_bounds.origin.y - top;
                                let track = (viewport - thumb_height).max(px(1.));
                                let percentage =
                                    ((ev.position.y - list_top - drag.y) / track).clamp(0., 1.);
                                scroll_handle.set_offset(point(px(0.), -(max_scroll * percentage)));
                                cx.notify(entity.entity_id());
                            });
                        },
                    )
                    .size_full(),
                ),
        )
        .into_any_element()
}
