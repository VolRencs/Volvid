use gpui::{Context, SharedString, Window, div, prelude::*, px};
use volvid_app::Route;

use crate::app::VolvidApp;
use crate::format;
use crate::theme::{self, ButtonKind, Palette};

pub fn home(
    app: &mut VolvidApp,
    window: &mut Window,
    cx: &mut Context<VolvidApp>,
    p: &Palette,
) -> impl IntoElement {
    let p = *p;
    let s = app.s();
    let locale = app.controller.state.locale;
    let missing =
        !app.controller.state.deps_checking && app.controller.state.deps.missing_required();
    let checking = app.controller.state.deps_checking;
    let folder = app.controller.state.downloads_dir.clone();
    let history: Vec<_> = app
        .controller
        .state
        .history
        .iter()
        .rev()
        .take(4)
        .cloned()
        .collect();
    let url_field = app.url_field(window, cx, &p);
    let url_error = app.controller.state.url_error.clone();

    let mut page = div()
        .id("page-home")
        .flex()
        .flex_col()
        .gap_5()
        .h_full()
        .overflow_y_scroll()
        .scrollbar_width(px(8.))
        .pb_6()
        .child(theme::page_header(
            s.home_title,
            Some(s.home_subtitle.to_owned()),
            &p,
        ));

    if checking {
        page = page.child(theme::loading(s.checking, &p));
    }

    if missing {
        page = page.child(
            div()
                .p_3()
                .rounded_lg()
                .bg(p.danger.opacity(0.09))
                .border_1()
                .border_color(p.danger.opacity(0.3))
                .flex()
                .items_center()
                .gap_3()
                .child(theme::icon("icons/alert.svg", 18., p.danger))
                .child(theme::body(s.deps_missing, &p).flex_1())
                .child(
                    theme::button_with_icon(
                        "home-open-deps",
                        "icons/settings.svg",
                        s.deps_title,
                        ButtonKind::Secondary,
                        true,
                        &p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.controller.set_route(Route::Settings);
                        cx.notify();
                    })),
                ),
        );
    }

    let analyze = theme::button_with_icon(
        "home-analyze",
        "icons/play.svg",
        s.analyze,
        ButtonKind::Primary,
        true,
        &p,
    )
    .on_click(cx.listener(|this, _, window, cx| {
        this.sync_url(cx);
        this.controller.analyze_url();
        window.focus(&this.root_focus, cx);
        cx.notify();
    }));

    let mut hero = theme::hero(&p)
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(theme::icon_tile("icons/link.svg", p.accent))
                .child(div().flex_1().min_w(px(0.)).child(url_field))
                .child(analyze),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    theme::button_with_icon(
                        "home-paste",
                        "icons/link.svg",
                        s.paste,
                        ButtonKind::Secondary,
                        true,
                        &p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.paste_url(cx))),
                )
                .child(
                    theme::button_with_icon(
                        "home-search",
                        "icons/search.svg",
                        s.search_youtube,
                        ButtonKind::Secondary,
                        true,
                        &p,
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.open_search(window, cx))),
                ),
        )
        .child(theme::muted(s.home_hint, &p));
    if let Some(error) = url_error {
        hero = hero.child(theme::notice("icons/alert.svg", error, p.danger));
    }
    page = page.child(hero);

    let location = theme::card(&p)
        .flex()
        .flex_col()
        .gap_3()
        .child(theme::card_heading(
            "icons/folder.svg",
            s.download_location,
            p.accent,
            &p,
        ))
        .child(
            div()
                .p_3()
                .rounded_lg()
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border)
                .truncate()
                .text_size(px(12.5))
                .text_color(p.muted)
                .child(folder.to_string_lossy().into_owned()),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(
                    theme::button_with_icon(
                        "home-choose",
                        "icons/folder.svg",
                        s.choose_folder,
                        ButtonKind::Secondary,
                        true,
                        &p,
                    )
                    .on_click(cx.listener(|this, _, _, _| this.controller.pick_folder())),
                )
                .child(
                    theme::button_with_icon(
                        "home-open-folder",
                        "icons/external.svg",
                        s.open_folder,
                        ButtonKind::Secondary,
                        true,
                        &p,
                    )
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.controller.open_folder(folder.clone());
                    })),
                ),
        );

    let mut recent = theme::card(&p).flex().flex_col().gap_3().child(
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_1().min_w(px(0.)).child(theme::card_heading(
                "icons/history.svg",
                s.recent,
                p.selection,
                &p,
            )))
            .when(!history.is_empty(), |this| {
                this.child(
                    theme::button(
                        "home-all-history",
                        s.nav_history,
                        ButtonKind::Ghost,
                        true,
                        &p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.controller.set_route(Route::Summary);
                        cx.notify();
                    })),
                )
            }),
    );
    if history.is_empty() {
        recent = recent.child(theme::empty_state(
            "icons/history.svg",
            s.no_history,
            "",
            &p,
        ));
    } else {
        let mut rows = Vec::new();
        for (index, item) in history.into_iter().enumerate() {
            let color = if item.ok { p.success } else { p.danger };
            let output = item.output_dir.clone();
            let stamp = format::timestamp(item.timestamp, locale);
            rows.push(
                div()
                    .id(SharedString::from(format!(
                        "history-{}-{index}",
                        item.timestamp
                    )))
                    .flex()
                    .items_center()
                    .gap_2()
                    .p_2()
                    .rounded_lg()
                    .hover(|this| this.bg(p.card_hover))
                    .child(div().size(px(8.)).rounded_full().bg(color))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.))
                                    .text_color(p.text)
                                    .child(item.label),
                            )
                            .child(theme::meta(stamp, &p)),
                    )
                    .child(
                        theme::button_with_icon(
                            SharedString::from(format!("open-{}-{index}", item.timestamp)),
                            "icons/external.svg",
                            s.open,
                            ButtonKind::Ghost,
                            true,
                            &p,
                        )
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.controller.open_folder(output.clone());
                        })),
                    ),
            );
        }
        recent = recent.children(rows);
    }

    page.child(
        div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap_4()
            .child(div().flex_1().min_w(px(320.)).child(location))
            .child(div().flex_1().min_w(px(320.)).child(recent)),
    )
}
