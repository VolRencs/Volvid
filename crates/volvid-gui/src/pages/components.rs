use gpui::{Div, ElementId, SharedString, Stateful, div, prelude::*, px};

use crate::theme::{self, Palette};

const SEGMENT_HEIGHT: f32 = 38.0;
const OPTION_HEIGHT: f32 = 46.0;
const COMPACT_HEIGHT: f32 = 34.0;
const CHIP_HEIGHT: f32 = 34.0;

fn control_texture(selected: bool, p: &Palette) -> (gpui::Hsla, gpui::Hsla) {
    if selected {
        (p.accent.opacity(0.14), p.accent)
    } else {
        (p.card_alt, p.border)
    }
}

pub(super) fn segment(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    p: &Palette,
) -> Stateful<Div> {
    let (bg, border) = control_texture(selected, p);
    div()
        .id(id)
        .h(px(SEGMENT_HEIGHT))
        .px_4()
        .flex()
        .items_center()
        .justify_center()
        .whitespace_nowrap()
        .rounded_lg()
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_color(if selected { p.text } else { p.muted })
        .text_size(px(13.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(move |this| {
            if selected {
                this.bg(p.accent.opacity(0.2))
            } else {
                this.bg(p.card_hover).text_color(p.text)
            }
        })
        .child(label.into())
}

/// Compact segmented choice used for workers and other dense controls.
pub(super) fn compact_segment(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    p: &Palette,
) -> Stateful<Div> {
    let (bg, border) = control_texture(selected, p);
    div()
        .id(id)
        .h(px(COMPACT_HEIGHT))
        .min_w(px(36.))
        .px_3()
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_color(if selected { p.text } else { p.muted })
        .text_size(px(12.5))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(move |this| {
            if selected {
                this.bg(p.accent.opacity(0.2))
            } else {
                this.bg(p.card_hover).text_color(p.text)
            }
        })
        .child(label.into())
}

pub(super) fn option_row(
    id: impl Into<ElementId>,
    selected: bool,
    label: &str,
    p: &Palette,
) -> Stateful<Div> {
    let (bg, border) = control_texture(selected, p);
    div()
        .id(id)
        .min_h(px(OPTION_HEIGHT))
        .w_full()
        .px_3()
        .py_2()
        .flex()
        .items_center()
        .gap_3()
        .rounded_lg()
        .bg(bg)
        .border_1()
        .border_color(border)
        .cursor_pointer()
        .hover(move |this| {
            if selected {
                this.bg(p.accent.opacity(0.2))
            } else {
                this.bg(p.card_hover).border_color(p.accent.opacity(0.35))
            }
        })
        .child(
            div()
                .size(px(18.))
                .flex_none()
                .rounded_md()
                .border_1()
                .border_color(if selected { p.accent } else { p.border })
                .bg(if selected { p.accent } else { p.card })
                .flex()
                .items_center()
                .justify_center()
                .when(selected, |this| {
                    this.child(theme::icon("icons/check.svg", 12., p.on_accent))
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(13.5))
                .line_height(px(19.))
                .font_weight(if selected {
                    gpui::FontWeight::SEMIBOLD
                } else {
                    gpui::FontWeight::NORMAL
                })
                .text_color(p.text)
                .child(label.to_owned()),
        )
}

pub(super) fn track_chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    p: &Palette,
) -> Stateful<Div> {
    let (bg, border) = control_texture(selected, p);
    div()
        .id(id)
        .h(px(CHIP_HEIGHT))
        .px_3()
        .flex()
        .items_center()
        .gap_1()
        .rounded_full()
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_color(if selected { p.text } else { p.muted })
        .text_size(px(12.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(move |this| {
            if selected {
                this.bg(p.accent.opacity(0.2))
            } else {
                this.bg(p.card_hover).text_color(p.text)
            }
        })
        .when(selected, |this| {
            this.child(theme::icon("icons/check.svg", 12., p.accent))
        })
        .child(label.into())
}
