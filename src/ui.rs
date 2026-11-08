use crate::theme;
use gpui_kit::prelude::*;
use gpui_kit::{App, ClickEvent, Div, ElementId, Hsla, SharedString, Stateful, Window, div};

pub fn spaced(text: &str) -> String {
    text.chars()
        .map(|glyph| glyph.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn panel(title: &str, hint: Option<String>, body: impl IntoElement) -> Div {
    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .border_b_1()
        .border_color(theme::line())
        .bg(theme::raised())
        .px_3()
        .py_1()
        .child(
            div()
                .text_xs()
                .text_color(theme::amber())
                .child(spaced(title)),
        )
        .children(hint.map(|hint| {
            div()
                .text_xs()
                .text_color(theme::ash())
                .child(spaced(&hint))
        }));

    div()
        .flex()
        .flex_col()
        .border_1()
        .border_color(theme::line())
        .bg(theme::panel())
        .child(header)
        .child(div().flex().flex_col().min_h_0().flex_1().p_3().child(body))
}

pub fn action_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (background, foreground, hovered) = if disabled {
        (theme::line(), theme::ash(), theme::line())
    } else if primary {
        (theme::amber(), theme::void(), theme::amber_lit())
    } else {
        (theme::raised(), theme::bone(), theme::line())
    };

    let button = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .px_6()
        .py_2()
        .border_1()
        .border_color(theme::edge())
        .bg(background)
        .text_color(foreground)
        .child(spaced(&label.into()));

    if disabled {
        return button;
    }

    button
        .cursor_pointer()
        .hover(move |style| style.bg(hovered))
        .on_click(on_click)
}

pub fn meter(value: f32, cells: usize) -> Div {
    let filled = ((value.clamp(0.0, 100.0) / 100.0) * cells as f32).round() as usize;

    div()
        .flex()
        .child(
            div()
                .text_color(theme::amber())
                .child("\u{2588}".repeat(filled)),
        )
        .child(
            div()
                .text_color(theme::line())
                .child("\u{2588}".repeat(cells.saturating_sub(filled))),
        )
}

pub fn field(label: &str, value: impl Into<SharedString>, tone: Hsla) -> Div {
    div()
        .flex()
        .items_baseline()
        .gap_2()
        .text_sm()
        .child(div().flex_none().text_color(theme::ash()).child(spaced(label)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .text_color(theme::line())
                .child("\u{b7}".repeat(80)),
        )
        .child(div().flex_none().text_color(tone).child(value.into()))
}

pub fn text_frame(focused: bool) -> Div {
    let border = if focused { theme::amber() } else { theme::line() };

    div()
        .flex()
        .items_center()
        .w_full()
        .border_1()
        .border_color(border)
        .bg(theme::void())
        .px_3()
        .py_2()
        .text_color(theme::bone())
}

pub fn label(text: &str) -> Div {
    div()
        .text_xs()
        .text_color(theme::ash())
        .child(spaced(text))
}

pub fn fault(message: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .text_color(theme::crimson())
        .child(message.into())
}
