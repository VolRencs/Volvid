use std::sync::Arc;

use gpui::{AnyElement, Context, SharedString, Window, div, prelude::*, px};
use volvid_app::{JobStatus, JobView, Route};
use volvid_i18n::{engine_error_text, format_bytes, format_elapsed};

use crate::app::VolvidApp;
use crate::theme::{self, ButtonKind, Palette};

pub fn downloads(
    app: &mut VolvidApp,
    _window: &mut Window,
    cx: &mut Context<VolvidApp>,
    p: &Palette,
) -> impl IntoElement {
    let p = *p;
    let s = app.s();
    let locale = app.controller.state.locale;
    let state = &app.controller.state;
    let running = state.active_jobs();
    let queued = state.queued_jobs();
    let paused = state.paused_jobs();
    let failed = state
        .jobs
        .iter()
        .filter(|job| job.status == JobStatus::Failed)
        .count();
    let has_pending = running + queued > 0;
    let has_finished = state.has_finished_jobs();
    let jobs: Vec<_> = state.jobs.iter().rev().cloned().collect();
    let in_progress: Vec<JobView> = jobs
        .iter()
        .filter(|job| job.status.is_pending())
        .cloned()
        .collect();
    let finished: Vec<JobView> = jobs
        .into_iter()
        .filter(|job| !job.status.is_pending())
        .collect();

    let summary = {
        let mut parts = vec![
            s.downloading_count.replace("%d", &running.to_string()),
            s.waiting_count.replace("%d", &queued.to_string()),
        ];
        if paused > 0 {
            parts.push(s.paused_count.replace("%d", &paused.to_string()));
        }
        parts.push(s.errors_count.replace("%d", &failed.to_string()));
        parts.join("  ·  ")
    };

    let pause_all = theme::button_with_icon(
        "queue-pause",
        "icons/pause.svg",
        s.pause_all,
        ButtonKind::Secondary,
        has_pending,
        &p,
    )
    .when(has_pending, |this| {
        this.on_click(cx.listener(|this, _, _, cx| {
            this.controller.pause_all_jobs();
            cx.notify();
        }))
    });
    let resume_all = theme::button_with_icon(
        "queue-resume",
        "icons/play.svg",
        s.resume_all,
        ButtonKind::Secondary,
        paused > 0,
        &p,
    )
    .when(paused > 0, |this| {
        this.on_click(cx.listener(|this, _, _, cx| {
            this.controller.resume_all_jobs();
            cx.notify();
        }))
    });
    let clear = theme::button_with_icon(
        "queue-clear",
        "icons/trash.svg",
        s.clear_finished,
        ButtonKind::Ghost,
        has_finished,
        &p,
    )
    .when(has_finished, |this| {
        this.on_click(cx.listener(|this, _, _, cx| {
            this.controller.clear_finished_jobs();
            cx.notify();
        }))
    });
    let new_download = theme::button_with_icon(
        "queue-new",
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
        .id("page-downloads")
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
                    theme::page_header(s.queue, Some(summary), &p)
                        .flex_1()
                        .min_w(px(300.)),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(pause_all)
                        .child(resume_all)
                        .child(clear)
                        .child(new_download),
                ),
        );

    if in_progress.is_empty() && finished.is_empty() {
        let start = theme::button_with_icon(
            "queue-empty-new",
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
        page = page.child(
            theme::card(&p)
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .child(theme::empty_state(
                    "icons/download.svg",
                    s.no_downloads,
                    s.no_downloads_hint,
                    &p,
                ))
                .child(start),
        );
        return page;
    }

    if !in_progress.is_empty() {
        page = page.child(section_heading(s.queue_in_progress, in_progress.len(), &p));
        for job in in_progress {
            let image = app.job_image(job.id).cloned();
            page = page.child(job_card(job, image, s, locale, &p, cx));
        }
    }
    if !finished.is_empty() {
        page = page.child(section_heading(s.queue_finished, finished.len(), &p));
        for job in finished {
            let image = app.job_image(job.id).cloned();
            page = page.child(job_card(job, image, s, locale, &p, cx));
        }
    }
    page
}

fn section_heading(label: &str, count: usize, p: &Palette) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .mt_1()
        .child(theme::section_title(label, p))
        .child(theme::badge(count.to_string(), p.muted))
}

fn job_card(
    job: JobView,
    image: Option<Arc<gpui::RenderImage>>,
    s: &volvid_i18n::Strings,
    locale: volvid_core::Locale,
    p: &Palette,
    cx: &mut Context<VolvidApp>,
) -> AnyElement {
    let status = job.status;
    let color = match status {
        JobStatus::Active => p.accent,
        JobStatus::Queued => p.selection,
        JobStatus::Paused => p.warning,
        JobStatus::Completed => p.success,
        JobStatus::Failed => p.danger,
        JobStatus::Cancelled => p.subtle,
    };
    let progress = if status == JobStatus::Completed {
        1.0
    } else {
        (job.progress() as f32 / 100.0).clamp(0.0, 1.0)
    };
    let has_image = image.is_some();
    let id = job.id;
    let title = job.title.clone();
    let detail = job.detail.clone();
    let output = job.output_dir.clone();

    let thumbnail = div()
        .w(px(132.))
        .h(px(78.))
        .flex_none()
        .rounded_lg()
        .overflow_hidden()
        .bg(p.track)
        .border_1()
        .border_color(p.border)
        .when_some(image, |this, image| {
            this.child(
                gpui::img(image)
                    .size_full()
                    .object_fit(gpui::ObjectFit::Cover),
            )
        })
        .when(!has_image, |this| {
            this.flex()
                .items_center()
                .justify_center()
                .child(theme::icon("icons/play.svg", 24., p.subtle))
        });

    let progress_bar = if status == JobStatus::Active {
        theme::progress_bar(p, progress, 7.)
    } else {
        theme::progress_bar_colored(p, progress, 7., color, color)
    };

    let mut actions = div().w(px(132.)).flex_none().flex().flex_col().gap_2();
    match status {
        JobStatus::Active => {
            actions = actions
                .child(
                    theme::button_with_icon(
                        SharedString::from(format!("job-pause-{id}")),
                        "icons/pause.svg",
                        s.pause,
                        ButtonKind::Secondary,
                        true,
                        p,
                    )
                    .w_full()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.controller.pause_job(id);
                        cx.notify();
                    })),
                )
                .child(
                    theme::button_with_icon(
                        SharedString::from(format!("job-cancel-{id}")),
                        "icons/close.svg",
                        s.cancel,
                        ButtonKind::Danger,
                        true,
                        p,
                    )
                    .w_full()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.controller.cancel_job(id);
                        cx.notify();
                    })),
                );
        }
        JobStatus::Paused => {
            actions = actions
                .child(
                    theme::button_with_icon(
                        SharedString::from(format!("job-resume-{id}")),
                        "icons/play.svg",
                        s.resume,
                        ButtonKind::Primary,
                        true,
                        p,
                    )
                    .w_full()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.controller.resume_job(id);
                        cx.notify();
                    })),
                )
                .child(
                    theme::button_with_icon(
                        SharedString::from(format!("job-cancel-{id}")),
                        "icons/close.svg",
                        s.cancel,
                        ButtonKind::Danger,
                        true,
                        p,
                    )
                    .w_full()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.controller.cancel_job(id);
                        cx.notify();
                    })),
                );
        }
        JobStatus::Queued => {
            actions = actions.child(
                theme::button_with_icon(
                    SharedString::from(format!("job-cancel-{id}")),
                    "icons/close.svg",
                    s.cancel,
                    ButtonKind::Danger,
                    true,
                    p,
                )
                .w_full()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.controller.cancel_job(id);
                    cx.notify();
                })),
            );
        }
        JobStatus::Failed => {
            actions = actions
                .child(
                    theme::button_with_icon(
                        SharedString::from(format!("job-retry-{id}")),
                        "icons/refresh.svg",
                        s.retry,
                        ButtonKind::Primary,
                        true,
                        p,
                    )
                    .w_full()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.controller.retry_job(id);
                        cx.notify();
                    })),
                )
                .child(
                    theme::button_with_icon(
                        SharedString::from(format!("job-remove-{id}")),
                        "icons/trash.svg",
                        s.remove,
                        ButtonKind::Ghost,
                        true,
                        p,
                    )
                    .w_full()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.controller.dismiss_job(id);
                        cx.notify();
                    })),
                );
        }
        JobStatus::Completed => {
            actions = actions
                .child(
                    theme::button_with_icon(
                        SharedString::from(format!("job-open-{id}")),
                        "icons/external.svg",
                        s.open_folder,
                        ButtonKind::Secondary,
                        true,
                        p,
                    )
                    .w_full()
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.controller.open_folder(output.clone());
                    })),
                )
                .child(
                    theme::button_with_icon(
                        SharedString::from(format!("job-dismiss-{id}")),
                        "icons/trash.svg",
                        s.remove,
                        ButtonKind::Ghost,
                        true,
                        p,
                    )
                    .w_full()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.controller.dismiss_job(id);
                        cx.notify();
                    })),
                );
        }
        JobStatus::Cancelled => {
            actions = actions.child(
                theme::button_with_icon(
                    SharedString::from(format!("job-dismiss-{id}")),
                    "icons/trash.svg",
                    s.remove,
                    ButtonKind::Ghost,
                    true,
                    p,
                )
                .w_full()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.controller.dismiss_job(id);
                    cx.notify();
                })),
            );
        }
    }

    theme::card(p)
        .p_4()
        .flex()
        .items_start()
        .gap_4()
        .when(status == JobStatus::Active, |this| {
            this.border_color(p.accent.opacity(0.45))
        })
        .child(thumbnail)
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .truncate()
                                .text_size(px(15.))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(title),
                        )
                        .child(theme::badge(
                            match status {
                                JobStatus::Queued => s.queued,
                                JobStatus::Active => s.downloading,
                                JobStatus::Paused => s.paused,
                                JobStatus::Completed => s.completed,
                                JobStatus::Failed => s.failed,
                                JobStatus::Cancelled => s.cancelled,
                            },
                            color,
                        )),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(p.muted)
                        .child(detail),
                )
                .child(progress_bar)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .truncate()
                                .text_size(px(12.))
                                .text_color(color)
                                .child(status_text(&job, s, locale)),
                        )
                        .child(theme::meta(job_meta(&job, s, locale), p)),
                ),
        )
        .child(actions)
        .into_any_element()
}

fn status_text(job: &JobView, s: &volvid_i18n::Strings, locale: volvid_core::Locale) -> String {
    match job.status {
        JobStatus::Queued => s.queued.to_owned(),
        JobStatus::Active => job
            .slots
            .iter()
            .find(|slot| slot.proc && !slot.label.is_empty())
            .map(|slot| slot.label.clone())
            .unwrap_or_else(|| format!("{}  {:.0}%", s.downloading, job.progress())),
        JobStatus::Paused => s.paused.to_owned(),
        JobStatus::Completed => s.completed.to_owned(),
        JobStatus::Failed => job
            .error
            .as_deref()
            .map(|error| engine_error_text(error, locale))
            .unwrap_or_else(|| s.download_failed.to_owned()),
        JobStatus::Cancelled => s.cancelled.to_owned(),
    }
}

fn job_meta(job: &JobView, s: &volvid_i18n::Strings, locale: volvid_core::Locale) -> String {
    let mut parts = Vec::new();
    if job.is_playlist && job.total > 0 {
        parts.push(format!("{} / {}", job.finished(), job.total));
    }
    let slot = job
        .slots
        .iter()
        .find(|slot| slot.proc || slot.speed_bps > 0 || slot.total_b > 0)
        .or_else(|| job.slots.first());
    if let Some(slot) = slot {
        if !slot.speed.is_empty() {
            parts.push(slot.speed.clone());
        }
        if slot.total_b > 0 {
            parts.push(format!(
                "{} / {}",
                format_bytes(slot.done_b, locale),
                format_bytes(slot.total_b, locale)
            ));
        }
        if slot.eta_secs > 0 && job.status.is_pending() {
            parts.push(format!(
                "{} {}",
                volvid_core::format_clock(slot.eta_secs),
                s.remaining
            ));
        }
    }
    if !job.status.is_pending() && job.started {
        parts.push(format_elapsed(job.elapsed.as_secs() as i64, locale));
    }
    parts.join("  ·  ")
}
