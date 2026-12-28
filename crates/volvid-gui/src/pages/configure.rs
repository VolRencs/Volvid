use gpui::{Context, SharedString, Window, div, linear_gradient, prelude::*, px};
use volvid_app::{FragmentMode, Route};
use volvid_core::{DownloadMode, format_duration};
use volvid_i18n::{format_bytes, format_videos, fragment_error_text};

use super::components::{option_row, segment, track_chip};
use crate::app::VolvidApp;
use crate::theme::{self, ButtonKind, Palette};

pub fn configure(
    app: &mut VolvidApp,
    window: &mut Window,
    cx: &mut Context<VolvidApp>,
    p: &Palette,
) -> impl IntoElement {
    let p = *p;
    let s = app.s();
    let locale = app.controller.state.locale;
    let title = app.controller.state.title_for_configure();
    let duration = app.controller.state.media_duration;
    let is_playlist = app.controller.state.is_playlist_mode();
    let selected_count = app.controller.state.selected_entries.len();
    let quality_error = app.controller.state.quality_error.clone();
    let thumbnail_loading = app.controller.state.thumbnail_loading;
    let thumbnail_error = app.controller.state.thumbnail_error;
    let target = app.controller.state.target.clone();
    let fragment_label = app
        .controller
        .state
        .draft
        .fragment_label(target.as_ref(), duration);

    let subtitle = if is_playlist {
        format!(
            "{}  ·  {}  ·  {}",
            s.configure_title,
            format_duration(duration),
            format_videos(selected_count, locale)
        )
    } else {
        format!(
            "{}  ·  {} {}",
            s.configure_title,
            s.duration,
            format_duration(duration)
        )
    };

    let header = div()
        .flex()
        .items_start()
        .gap_3()
        .child(
            theme::button_with_icon(
                "configure-back",
                "icons/arrow-left.svg",
                s.back,
                ButtonKind::Secondary,
                true,
                &p,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                let route = if this.controller.state.is_playlist_mode() {
                    Route::Playlist
                } else {
                    Route::Home
                };
                this.controller.set_route(route);
                cx.notify();
            })),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap_1()
                .child(theme::page_title(
                    if title.is_empty() {
                        s.configure_title.to_owned()
                    } else {
                        title.clone()
                    },
                    &p,
                ))
                .child(theme::meta(subtitle, &p)),
        );

    let mode = app.controller.state.draft.mode;
    let mut modes = div().flex().flex_wrap().gap_2();
    for (value, icon_path, label, description) in [
        (
            DownloadMode::Video,
            "icons/film.svg",
            s.mode_video,
            s.mode_video_desc,
        ),
        (
            DownloadMode::Audio,
            "icons/music.svg",
            s.mode_audio,
            s.mode_audio_desc,
        ),
        (
            DownloadMode::Thumbnail,
            "icons/image.svg",
            s.mode_thumbnail,
            s.mode_thumbnail_desc,
        ),
    ] {
        let selected = mode == value;
        modes = modes.child(
            div()
                .id(SharedString::from(format!("mode-{value:?}")))
                .flex_1()
                .min_w(px(148.))
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .rounded_lg()
                .bg(if selected {
                    p.accent.opacity(0.13)
                } else {
                    p.card_alt
                })
                .border_1()
                .border_color(if selected { p.accent } else { p.border })
                .cursor_pointer()
                .hover(move |this| {
                    if selected {
                        this.bg(p.accent.opacity(0.19))
                    } else {
                        this.bg(p.card_hover).border_color(p.accent.opacity(0.35))
                    }
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.controller.set_mode(value);
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(theme::icon(
                            icon_path,
                            18.,
                            if selected { p.accent } else { p.muted },
                        ))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(14.))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(label),
                        )
                        .when(selected, |this| {
                            this.child(theme::icon("icons/check.svg", 14., p.accent))
                        }),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .line_height(px(15.))
                        .text_color(p.muted)
                        .child(description),
                ),
        );
    }

    let choices = app.controller.state.quality_choices.clone();
    let selected_quality = app.controller.state.draft.quality.clone();
    let profiles = app.controller.state.draft.video_profiles(locale);
    let audio_profiles = app.controller.state.draft.audio_profiles(locale);
    let video_index = app.controller.state.draft.video_profile_index;
    let audio_index = app.controller.state.draft.audio_profile_index;
    let quality_loading = app.controller.state.quality_loading;

    let mut left = div().flex().flex_col().gap_4().child(modes);
    match mode {
        DownloadMode::Video => {
            let mut quality_card = theme::card(&p).flex().flex_col().gap_3().child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w(px(0.)).child(theme::card_heading(
                        "icons/film.svg",
                        s.quality_title,
                        p.accent,
                        &p,
                    )))
                    .when(quality_loading, |this| {
                        this.child(theme::loading(s.loading_quality, &p))
                    }),
            );
            for choice in choices {
                let selected = selected_quality.as_ref().is_some_and(|current| {
                    current.height == choice.height
                        && current.best == choice.best
                        && current.worst == choice.worst
                });
                let label = volvid_i18n::quality_label(&choice, locale);
                let value = choice.clone();
                quality_card = quality_card.child(
                    option_row(
                        SharedString::from(format!("quality-{}", choice.height)),
                        selected,
                        &label,
                        &p,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.controller.state.draft.quality = Some(value.clone());
                        this.controller.state.draft.video_profile_index = 0;
                        cx.notify();
                    })),
                );
            }
            if let Some(error) = quality_error {
                quality_card =
                    quality_card.child(theme::notice("icons/alert.svg", error, p.warning));
            }
            left = left.child(quality_card);

            let mut formats = theme::card(&p)
                .flex()
                .flex_col()
                .gap_2()
                .child(theme::card_heading(
                    "icons/download.svg",
                    s.format_title,
                    p.selection,
                    &p,
                ));
            for (index, profile) in profiles.iter().enumerate() {
                formats = formats.child(
                    option_row(
                        SharedString::from(format!("format-{index}")),
                        video_index == index,
                        &profile.label,
                        &p,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.controller.state.draft.video_profile_index = index;
                        cx.notify();
                    })),
                );
            }
            left = left.child(formats);
            left = left.child(advanced_tracks(app, cx, &p, true));
            left = left.child(fragment_card(app, window, cx, &p));
        }
        DownloadMode::Audio => {
            let mut card = theme::card(&p)
                .flex()
                .flex_col()
                .gap_2()
                .child(theme::card_heading(
                    "icons/music.svg",
                    s.audio_title,
                    p.accent,
                    &p,
                ));
            for (index, profile) in audio_profiles.iter().enumerate() {
                card = card.child(
                    option_row(
                        SharedString::from(format!("audio-{index}")),
                        audio_index == index,
                        &profile.label,
                        &p,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.controller.state.draft.audio_profile_index = index;
                        cx.notify();
                    })),
                );
            }
            left = left.child(card);
            left = left.child(advanced_tracks(app, cx, &p, false));
            left = left.child(fragment_card(app, window, cx, &p));
        }
        DownloadMode::Thumbnail => {
            left = left.child(
                theme::card(&p)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(theme::card_heading(
                        "icons/image.svg",
                        s.thumbnail_title,
                        p.selection,
                        &p,
                    ))
                    .child(theme::muted(s.thumbnail_hint, &p)),
            );
        }
    }

    let folder = app.controller.state.downloads_dir.clone();
    left = left.child(
        theme::card(&p)
            .flex()
            .flex_col()
            .gap_3()
            .child(theme::card_heading(
                "icons/folder.svg",
                s.output_folder,
                p.warning,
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
                            "configure-choose",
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
                            "configure-open",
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
            ),
    );

    let preview = app.preview().cloned();
    let profile = app.controller.state.draft.profile(locale);
    let size = estimate_size(app);
    let quality_ready = mode != DownloadMode::Video || !app.controller.state.quality_loading;
    let ready = app.controller.state.deps.ytrust.available
        && !app.controller.state.deps_checking
        && !app.controller.state.probe_loading
        && quality_ready;

    let mut summary = theme::card(&p).flex().flex_col().gap_3();
    if let Some(image) = preview {
        summary = summary.child(
            div()
                .h(px(172.))
                .w_full()
                .rounded_lg()
                .overflow_hidden()
                .bg(p.track)
                .child(
                    gpui::img(image)
                        .size_full()
                        .object_fit(gpui::ObjectFit::Cover),
                ),
        );
    } else if thumbnail_loading {
        summary = summary.child(
            div()
                .h(px(140.))
                .w_full()
                .rounded_lg()
                .bg(p.track)
                .border_1()
                .border_color(p.border)
                .flex()
                .items_center()
                .justify_center()
                .child(theme::loading(s.loading, &p)),
        );
    } else if thumbnail_error {
        summary = summary.child(theme::notice(
            "icons/alert.svg",
            s.thumbnail_failed,
            p.warning,
        ));
    } else {
        summary = summary.child(
            div()
                .h(px(140.))
                .w_full()
                .rounded_lg()
                .bg(linear_gradient(
                    135.,
                    gpui::linear_color_stop(p.track, 0.0),
                    gpui::linear_color_stop(p.accent.opacity(0.24), 1.0),
                ))
                .border_1()
                .border_color(p.border)
                .flex()
                .items_center()
                .justify_center()
                .child(theme::icon("icons/play.svg", 28., p.muted)),
        );
    }
    summary = summary
        .child(theme::section_title(s.configure_title, &p))
        .child(
            div()
                .text_size(px(14.))
                .line_height(px(20.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(p.text)
                .child(profile.label.clone()),
        );
    if !fragment_label.is_empty() {
        summary = summary.child(theme::meta(
            format!("{}: {fragment_label}", s.trim_title),
            &p,
        ));
    }
    summary = summary
        .child(theme::divider(&p))
        .child(theme::section_title(s.estimated_size, &p))
        .child(
            div()
                .text_size(px(26.))
                .line_height(px(32.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(p.text)
                .child(if size > 0 {
                    format_bytes(size, locale)
                } else {
                    "—".to_owned()
                }),
        );
    if is_playlist {
        summary = summary.child(theme::meta(format_videos(selected_count, locale), &p));
    }
    let download = theme::button_with_icon(
        "configure-download",
        "icons/download.svg",
        s.download_button,
        ButtonKind::Primary,
        ready,
        &p,
    )
    .w_full()
    .when(ready, |this| {
        this.on_click(cx.listener(|this, _, _, cx| {
            this.controller.start_download();
            cx.notify();
        }))
    });
    summary = summary.child(download);
    if !app.controller.state.deps.ytrust.available {
        summary = summary.child(theme::notice("icons/alert.svg", s.missing_ytrust, p.danger));
    }

    div()
        .id("page-configure")
        .flex()
        .flex_col()
        .gap_4()
        .h_full()
        .overflow_y_scroll()
        .scrollbar_width(px(8.))
        .pb_6()
        .child(header)
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap_4()
                .child(div().flex_1().min_w(px(360.)).child(left))
                .child(div().w(px(320.)).flex_none().child(summary)),
        )
}

fn advanced_tracks(
    app: &mut VolvidApp,
    cx: &mut Context<VolvidApp>,
    p: &Palette,
    show_subs: bool,
) -> impl IntoElement {
    let s = app.s();
    let audio = app.controller.state.audio_tracks.clone();
    let subs = app.controller.state.sub_tracks.clone();
    let selected_audio = app.controller.state.draft.audio_langs.clone();
    let selected_subs = app.controller.state.draft.sub_langs.clone();
    let loading_tracks = app.controller.state.probe_loading;
    let tracks_error = app.controller.state.tracks_error.clone();
    let mut card = theme::card(p)
        .flex()
        .flex_col()
        .gap_3()
        .child(theme::card_heading(
            "icons/music.svg",
            if show_subs {
                s.advanced
            } else {
                s.audio_tracks_title
            },
            p.accent,
            p,
        ));
    if loading_tracks {
        card = card.child(theme::loading(s.loading_tracks, p));
    }
    if audio.len() > 1 {
        card = card.child(theme::section_title(s.audio_tracks_title, p));
        let mut chips = div().flex().flex_wrap().gap_2();
        for track in &audio {
            let lang = track.lang.clone();
            let checked = selected_audio.contains(&lang);
            chips = chips.child(
                track_chip(
                    SharedString::from(format!("audio-track-{lang}")),
                    lang.clone(),
                    checked,
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.controller.state.draft.audio_langs.remove(&lang) {
                        this.controller.state.draft.audio_langs.insert(lang.clone());
                    }
                    cx.notify();
                })),
            );
        }
        card = card.child(chips);
    }
    if !show_subs && selected_audio.len() > 1 {
        card = card.child(theme::muted(s.audio_tracks_separate, p));
    }
    if show_subs && !subs.is_empty() {
        card = card.child(theme::section_title(s.subtitles_title, p));
        let mut chips = div().flex().flex_wrap().gap_2();
        for track in &subs {
            let lang = track.lang.clone();
            let checked = selected_subs.contains(&lang);
            let label = if track.auto {
                format!("{lang} ({})", s.auto_subtitle)
            } else {
                lang.clone()
            };
            chips = chips.child(
                track_chip(
                    SharedString::from(format!("sub-track-{lang}")),
                    label,
                    checked,
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.controller.state.draft.sub_langs.remove(&lang) {
                        this.controller.state.draft.sub_langs.insert(lang.clone());
                    }
                    cx.notify();
                })),
            );
        }
        card = card.child(chips);
    }
    if let Some(error) = tracks_error {
        card = card.child(theme::notice("icons/alert.svg", error, p.warning));
    }
    if !loading_tracks && audio.len() <= 1 {
        card = card.child(theme::muted(s.no_audio_tracks, p));
    }
    if show_subs && !loading_tracks && subs.is_empty() {
        card = card.child(theme::muted(s.no_subtitles, p));
    }
    card
}

fn fragment_card(
    app: &mut VolvidApp,
    window: &mut Window,
    cx: &mut Context<VolvidApp>,
    p: &Palette,
) -> impl IntoElement {
    let s = app.s();
    let locale = app.controller.state.locale;
    let is_playlist = app.controller.state.is_playlist_mode();
    let duration = app.controller.state.media_duration;
    let target = app.controller.state.target.clone();
    let mode = app.controller.state.draft.fragment_mode;
    let can_url = app
        .controller
        .state
        .draft
        .can_use_url_start(target.as_ref(), duration);
    let fragment = app
        .controller
        .state
        .draft
        .fragment(target.as_ref(), duration);
    let error = fragment
        .as_ref()
        .err()
        .map(|err| fragment_error_text(*err, duration, locale));
    let label = fragment
        .as_ref()
        .ok()
        .map(|fragment| volvid_core::format_fragment_label(fragment.as_ref()))
        .unwrap_or_default();

    let mut card = theme::card(p)
        .flex()
        .flex_col()
        .gap_3()
        .child(theme::card_heading(
            "icons/scissors.svg",
            s.trim_title,
            p.warning,
            p,
        ));
    if is_playlist {
        return card
            .child(theme::notice(
                "icons/info.svg",
                s.trim_playlist_unavailable,
                p.warning,
            ))
            .into_any_element();
    }

    let full = segment("fragment-none", s.full_media, mode == FragmentMode::None, p).on_click(
        cx.listener(|this, _, _, cx| {
            this.controller.state.draft.fragment_mode = FragmentMode::None;
            cx.notify();
        }),
    );
    let from_url = segment(
        "fragment-url",
        s.from_url_timestamp,
        mode == FragmentMode::FromUrl,
        p,
    );
    let from_url = if can_url {
        from_url.on_click(cx.listener(|this, _, _, cx| {
            this.controller.state.draft.fragment_mode = FragmentMode::FromUrl;
            cx.notify();
        }))
    } else {
        from_url.opacity(0.45)
    };
    let custom = segment(
        "fragment-custom",
        s.custom_range,
        mode == FragmentMode::Custom,
        p,
    )
    .on_click(cx.listener(|this, _, _, cx| {
        this.controller.state.draft.fragment_mode = FragmentMode::Custom;
        cx.notify();
    }));

    card = card.child(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(full)
            .child(from_url)
            .child(custom),
    );

    if mode == FragmentMode::Custom {
        let start = app.fragment_start_field(window, cx, p);
        let end = app.fragment_end_field(window, cx, p);
        card = card.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(div().w(px(112.)).child(start))
                .child(theme::muted("—", p))
                .child(div().w(px(112.)).child(end))
                .child(theme::meta(s.trim_hint, p)),
        );
    } else {
        card = card.child(theme::meta(s.trim_hint, p));
    }
    if let Some(error) = error {
        card = card.child(theme::notice("icons/alert.svg", error, p.warning));
    } else if !label.is_empty() {
        card = card.child(theme::meta(format!("{}: {label}", s.trim_title), p));
    }
    card.into_any_element()
}

fn estimate_size(app: &VolvidApp) -> i64 {
    if app.controller.state.draft.mode != DownloadMode::Video {
        return 0;
    }
    app.controller
        .state
        .draft
        .quality
        .as_ref()
        .map(|quality| quality.size_bytes)
        .unwrap_or(0)
}
