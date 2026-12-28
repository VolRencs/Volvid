use gpui::{
    Div, ElementId, Hsla, SharedString, Stateful, WindowAppearance, div, linear_color_stop,
    linear_gradient, prelude::*, px, relative, rgb,
};
use volvid_engine::Theme as ConfigTheme;

pub const BUTTON_HEIGHT: f32 = 42.0;
pub const GHOST_HEIGHT: f32 = 36.0;
pub const FONT_FAMILY: &str = "Onest";

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Hsla,
    pub bg_bottom: Hsla,
    pub panel: Hsla,
    pub card: Hsla,
    pub card_hover: Hsla,
    pub card_alt: Hsla,
    pub border: Hsla,
    pub divider: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub subtle: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub on_accent: Hsla,
    pub selection: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub track: Hsla,
    pub logo_accent: Hsla,
    pub overlay: Hsla,
}

fn color(value: u32) -> Hsla {
    rgb(value).into()
}

pub fn palette(theme: ConfigTheme, appearance: WindowAppearance) -> Palette {
    let dark = match theme {
        ConfigTheme::Dark => true,
        ConfigTheme::Light => false,
        ConfigTheme::System => matches!(
            appearance,
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ),
    };
    if dark {
        dark_palette()
    } else {
        light_palette()
    }
}

fn dark_palette() -> Palette {
    Palette {
        bg: color(0x0B0E15),
        bg_bottom: color(0x06080D),
        panel: color(0x0D1017),
        card: color(0x141925),
        card_hover: color(0x1B2231),
        card_alt: color(0x10141D),
        border: color(0x293145),
        divider: color(0x1E2534),
        text: color(0xF4F6FB),
        muted: color(0x9BA7BD),
        subtle: color(0x7F8BA2),
        accent: color(0xFF6B5E),
        accent_hover: color(0xFF8C7D),
        on_accent: color(0x160A09),
        selection: color(0x4CC9F0),
        success: color(0x4AD6A0),
        warning: color(0xF4B95C),
        danger: color(0xFF7070),
        track: color(0x232C3D),
        logo_accent: color(0xEA231B),
        overlay: rgb(0x03050A).into(),
    }
}

fn light_palette() -> Palette {
    Palette {
        bg: color(0xF4F6FB),
        bg_bottom: color(0xE8EDF6),
        panel: color(0xFFFFFF),
        card: color(0xFFFFFF),
        card_hover: color(0xF1F4FA),
        card_alt: color(0xF7F9FD),
        border: color(0xDCE3EE),
        divider: color(0xE9EEF5),
        text: color(0x151B27),
        muted: color(0x58657A),
        subtle: color(0x697688),
        accent: color(0xD23A2C),
        accent_hover: color(0xB62D22),
        on_accent: color(0xFFFFFF),
        selection: color(0x0B7FA5),
        success: color(0x0D7A50),
        warning: color(0x936000),
        danger: color(0xC22F3E),
        track: color(0xE6ECF4),
        logo_accent: color(0xEA231B),
        overlay: rgb(0x0A0F1A).into(),
    }
}

pub fn input_style(p: &Palette) -> crate::text_input::TextInputStyle {
    crate::text_input::TextInputStyle {
        text: p.text,
        placeholder: p.subtle,
        background: p.card_alt,
        border: p.border,
        focus: p.accent,
        cursor: p.accent,
        selection: p.accent.opacity(0.28),
        height: BUTTON_HEIGHT,
    }
}

pub fn card(p: &Palette) -> Div {
    div()
        .p_5()
        .rounded_xl()
        .bg(p.card)
        .border_1()
        .border_color(p.border)
        .shadow_sm()
}

pub fn hero(p: &Palette) -> Div {
    div()
        .p_5()
        .rounded_xl()
        .border_1()
        .border_color(p.border)
        .bg(linear_gradient(
            135.,
            linear_color_stop(p.card, 0.0),
            linear_color_stop(p.accent.opacity(0.13), 1.0),
        ))
        .shadow_md()
}

/// Renders the two-colour VOLVID wordmark. GPUI tints SVG masks with a single
/// colour, so the wordmark is split into two layers with independent colours.
pub fn brand_logo(p: &Palette) -> Div {
    div()
        .relative()
        .w(px(148.))
        .h(px(31.))
        .flex_none()
        .child(
            gpui::svg()
                .path("icons/volvid-logo-vol.svg")
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .w(px(148.))
                .h(px(31.))
                .text_color(p.text),
        )
        .child(
            gpui::svg()
                .path("icons/volvid-logo-vid.svg")
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .w(px(148.))
                .h(px(31.))
                .text_color(p.logo_accent),
        )
}

pub fn page_header(title: impl Into<SharedString>, subtitle: Option<String>, p: &Palette) -> Div {
    let mut header = div().flex().flex_col().gap_1().child(page_title(title, p));
    if let Some(subtitle) = subtitle.filter(|text| !text.is_empty()) {
        header = header.child(
            div()
                .text_size(px(14.))
                .line_height(px(20.))
                .text_color(p.muted)
                .child(subtitle),
        );
    }
    header
}

pub fn page_title(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .text_size(px(28.))
        .line_height(px(34.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(p.text)
        .truncate()
        .child(text.into())
}

pub fn section_title(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .text_size(px(12.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(p.muted)
        .child(text.into())
}

pub fn muted(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(p.muted)
        .child(text.into())
}

pub fn meta(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(p.muted)
        .child(text.into())
}

pub fn body(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .text_size(px(14.))
        .line_height(px(20.))
        .text_color(p.text)
        .child(text.into())
}

/// Inline status/error strip used across pages.
pub fn notice(icon_path: &'static str, text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .p_3()
        .rounded_lg()
        .bg(color.opacity(0.1))
        .border_1()
        .border_color(color.opacity(0.32))
        .flex()
        .items_center()
        .gap_3()
        .child(icon(icon_path, 17., color))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(color)
                .child(text.into()),
        )
}

/// Small loading row for async sections.
pub fn loading(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(div().size(px(8.)).rounded_full().bg(p.accent).shadow_sm())
        .child(
            div()
                .text_size(px(12.5))
                .text_color(p.muted)
                .child(text.into()),
        )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Soft,
    Ghost,
    Danger,
}

fn button_height(kind: ButtonKind) -> f32 {
    match kind {
        ButtonKind::Ghost => GHOST_HEIGHT,
        _ => BUTTON_HEIGHT,
    }
}

fn button_text_color(kind: ButtonKind, p: &Palette) -> Hsla {
    match kind {
        ButtonKind::Primary => p.on_accent,
        ButtonKind::Soft => p.accent,
        ButtonKind::Danger => p.danger,
        ButtonKind::Secondary => p.text,
        ButtonKind::Ghost => p.muted,
    }
}

fn style_button(
    mut button: Stateful<Div>,
    kind: ButtonKind,
    enabled: bool,
    p: &Palette,
) -> Stateful<Div> {
    let text_color = button_text_color(kind, p);
    button = button
        .h(px(button_height(kind)))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .whitespace_nowrap()
        .rounded_lg()
        .text_size(px(if kind == ButtonKind::Ghost { 13. } else { 13.5 }))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(text_color);
    match kind {
        ButtonKind::Primary => {
            button = button
                .px_4()
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(p.accent, 0.0),
                    linear_color_stop(p.accent_hover, 1.0),
                ))
                .shadow_sm();
        }
        ButtonKind::Secondary => {
            button = button
                .px_4()
                .bg(p.card_hover)
                .border_1()
                .border_color(p.border);
        }
        ButtonKind::Soft => {
            button = button
                .px_4()
                .bg(p.accent.opacity(0.12))
                .border_1()
                .border_color(p.accent.opacity(0.28));
        }
        ButtonKind::Danger => {
            button = button
                .px_4()
                .bg(p.danger.opacity(0.08))
                .border_1()
                .border_color(p.danger.opacity(0.35));
        }
        ButtonKind::Ghost => {
            button = button.px_3();
        }
    }
    if !enabled {
        return button.opacity(0.4);
    }
    button = button.cursor_pointer();
    match kind {
        ButtonKind::Primary => button
            .hover(|this| this.opacity(0.92))
            .active(|this| this.opacity(0.82)),
        ButtonKind::Secondary => button
            .hover(|this| this.border_color(p.accent.opacity(0.55)).bg(p.card_hover))
            .active(|this| this.opacity(0.82)),
        ButtonKind::Soft => button
            .hover(|this| this.bg(p.accent.opacity(0.2)))
            .active(|this| this.opacity(0.82)),
        ButtonKind::Danger => button
            .hover(|this| this.bg(p.danger.opacity(0.16)))
            .active(|this| this.opacity(0.82)),
        ButtonKind::Ghost => button
            .hover(|this| this.bg(p.card_hover).text_color(p.text))
            .active(|this| this.opacity(0.8)),
    }
}

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: ButtonKind,
    enabled: bool,
    p: &Palette,
) -> Stateful<Div> {
    let button = div().id(id).child(label.into());
    style_button(button, kind, enabled, p)
}

pub fn button_with_icon(
    id: impl Into<ElementId>,
    icon_path: &'static str,
    label: impl Into<SharedString>,
    kind: ButtonKind,
    enabled: bool,
    p: &Palette,
) -> Stateful<Div> {
    let button = div()
        .id(id)
        .child(icon(icon_path, 16., button_text_color(kind, p)))
        .child(label.into());
    style_button(button, kind, enabled, p)
}

pub fn icon_button(
    id: impl Into<ElementId>,
    icon_path: &'static str,
    kind: ButtonKind,
    p: &Palette,
) -> Stateful<Div> {
    let color = button_text_color(kind, p);
    let mut button = div()
        .id(id)
        .size(px(if kind == ButtonKind::Ghost { 34. } else { 40. }))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_lg()
        .text_color(color);
    match kind {
        ButtonKind::Primary => {
            button = button.bg(p.accent);
        }
        ButtonKind::Secondary => {
            button = button.bg(p.card_hover).border_1().border_color(p.border);
        }
        ButtonKind::Soft => {
            button = button
                .bg(p.accent.opacity(0.12))
                .border_1()
                .border_color(p.accent.opacity(0.28));
        }
        ButtonKind::Danger => {
            button = button
                .bg(p.danger.opacity(0.08))
                .border_1()
                .border_color(p.danger.opacity(0.35));
        }
        ButtonKind::Ghost => {}
    }
    button
        .cursor_pointer()
        .hover(|this| match kind {
            ButtonKind::Primary => this.opacity(0.9),
            ButtonKind::Secondary => this.border_color(p.accent.opacity(0.55)),
            ButtonKind::Soft => this.bg(p.accent.opacity(0.2)),
            ButtonKind::Danger => this.bg(p.danger.opacity(0.16)),
            ButtonKind::Ghost => this.bg(p.card_hover).text_color(p.text),
        })
        .child(icon(icon_path, 18., color))
}

pub fn badge(text: impl Into<SharedString>, fg: Hsla) -> Div {
    div()
        .px_2()
        .py(px(3.))
        .rounded_full()
        .bg(fg.opacity(0.12))
        .border_1()
        .border_color(fg.opacity(0.35))
        .text_color(fg)
        .text_size(px(11.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .child(text.into())
}

pub fn icon(path: &'static str, size: f32, color: Hsla) -> gpui::Svg {
    gpui::svg().path(path).size(px(size)).text_color(color)
}

/// Small tinted square used as a visual anchor for card headers and rows.
pub fn icon_tile(path: &'static str, color: Hsla) -> Div {
    div()
        .size(px(34.))
        .flex_none()
        .rounded_lg()
        .bg(color.opacity(0.12))
        .border_1()
        .border_color(color.opacity(0.24))
        .flex()
        .items_center()
        .justify_center()
        .text_color(color)
        .child(icon(path, 17., color))
}

pub fn progress_bar(p: &Palette, fraction: f32, height: f32) -> Div {
    progress_bar_colored(p, fraction, height, p.accent, p.selection)
}

pub fn progress_bar_colored(
    p: &Palette,
    fraction: f32,
    height: f32,
    start: Hsla,
    end: Hsla,
) -> Div {
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    div()
        .h(px(height))
        .w_full()
        .rounded_full()
        .bg(p.track)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(fraction))
                .rounded_full()
                .bg(linear_gradient(
                    90.,
                    linear_color_stop(start, 0.0),
                    linear_color_stop(end, 1.0),
                )),
        )
}

pub fn empty_state(
    icon_path: &'static str,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    p: &Palette,
) -> Div {
    let subtitle = subtitle.into();
    let mut state = div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .py_8()
        .child(
            div()
                .size(px(46.))
                .rounded_xl()
                .bg(p.card_hover)
                .border_1()
                .border_color(p.border)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(icon_path, 20., p.accent)),
        )
        .child(
            div()
                .text_size(px(15.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(p.text)
                .child(title.into()),
        );
    if !subtitle.is_empty() {
        state = state.child(
            div()
                .max_w(px(360.))
                .text_center()
                .child(muted(subtitle, p)),
        );
    }
    state
}

pub fn divider(p: &Palette) -> Div {
    div().h(px(1.)).w_full().bg(p.divider)
}

pub fn card_heading(
    icon_path: &'static str,
    title: impl Into<SharedString>,
    color: Hsla,
    p: &Palette,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .child(icon_tile(icon_path, color))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(15.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(p.text)
                .child(title.into()),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_uses_two_distinct_layers_in_both_themes() {
        let dark = dark_palette();
        let light = light_palette();
        assert_ne!(dark.text, dark.logo_accent);
        assert_ne!(light.text, light.logo_accent);
        assert_eq!(dark.logo_accent, rgb(0xEA231B).into());
        assert_eq!(light.logo_accent, rgb(0xEA231B).into());
        assert!(!include_bytes!("../../../assets/icons/volvid-logo-vol.svg").is_empty());
        assert!(!include_bytes!("../../../assets/icons/volvid-logo-vid.svg").is_empty());
    }
}
