use crate::auth::{self, AuthState};
use crate::screens::hosting::Hosting;
use crate::screens::login::{Login, LoginEvent};
use crate::screens::play::Play;
use crate::{assets, rt, theme, ui};
use gpui_kit::base::InteractiveElementExt;
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Entity, FocusHandle, Focusable, MouseButton, SharedString, Window, WindowControlArea,
    div, img, px,
};

gpui_kit::actions!(launcher, [GoPlay, GoHosting, GoOptions]);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Play,
    Hosting,
    Options,
}

impl Screen {
    fn title(self) -> &'static str {
        match self {
            Screen::Play => "PLAY",
            Screen::Hosting => "HOSTING",
            Screen::Options => "OPTIONS",
        }
    }

    fn shortcut(self) -> &'static str {
        match self {
            Screen::Play => "F1",
            Screen::Hosting => "F2",
            Screen::Options => "F5",
        }
    }

    fn note(self) -> &'static str {
        match self {
            Screen::Options => "Install path, channel and launch arguments.",
            _ => "",
        }
    }
}

const NAV: [Screen; 3] = [
    Screen::Play,
    Screen::Hosting,
    Screen::Options,
];

pub struct Launcher {
    auth: AuthState,
    screen: Screen,
    booting: bool,
    dragging: bool,
    focus: FocusHandle,
    login: Entity<Login>,
    play: Option<Entity<Play>>,
    hosting: Option<Entity<Hosting>>,
}

impl Focusable for Launcher {
    fn focus_handle(&self, _cx: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Launcher {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let login = cx.new(|cx| Login::new(window, cx));

        cx.subscribe_in(&login, window, |this, _, event: &LoginEvent, window, cx| {
            let LoginEvent::Authenticated(state) = event;

            this.auth = state.clone();
            this.screen = Screen::Play;
            this.ensure(window, cx);
            cx.notify();
        })
        .detach();

        cx.spawn(async move |this, cx| {
            let state = rt::run(auth::state()).await.unwrap_or_default();

            let _ = this.update(cx, |this, cx| {
                this.auth = state;
                this.booting = false;
                cx.notify();
            });
        })
        .detach();

        Self {
            auth: AuthState::default(),
            screen: Screen::Play,
            booting: true,
            dragging: false,
            focus: cx.focus_handle(),
            login,
            play: None,
            hosting: None,
        }
    }

    fn ensure(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.screen {
            Screen::Play if self.play.is_none() => {
                self.play = Some(cx.new(|cx| Play::new(cx)));
            }

            Screen::Hosting if self.hosting.is_none() => {
                self.hosting = Some(cx.new(|cx| Hosting::new(window, cx)));
            }

            _ => {}
        }
    }

    fn navigate(&mut self, screen: Screen, window: &mut Window, cx: &mut Context<Self>) {
        if !self.auth.signed_in {
            return;
        }

        self.screen = screen;
        self.ensure(window, cx);
        cx.notify();
    }

    fn sign_out(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let state = rt::run(auth::logout()).await;

            let _ = this.update(cx, |this, cx| {
                this.auth = state;
                this.screen = Screen::Play;
                this.play = None;
                this.hosting = None;
                cx.notify();
            });
        })
        .detach();
    }

    fn title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let control = |id: &'static str,
                       glyph: &'static str,
                       danger: bool,
                       press: Box<dyn Fn(&mut Window)>| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .w(px(36.0))
                .h(px(24.0))
                .border_1()
                .border_color(theme::edge())
                .bg(theme::raised())
                .text_color(theme::ash())
                .cursor_pointer()
                .hover(move |style| {
                    if danger {
                        return style.bg(theme::crimson()).text_color(theme::bone());
                    }

                    style.bg(theme::line()).text_color(theme::bone())
                })
                .child(glyph)
                .on_click(move |_, window, _| press(window))
        };

        div()
            .id("title-bar")
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(theme::line())
            .bg(theme::panel())
            .pl_3()
            .pr_1()
            .py_2()
            .child(
                div()
                    .id("drag-region")
                    .flex()
                    .flex_1()
                    .items_center()
                    .h(px(32.0))
                    .window_control_area(WindowControlArea::Drag)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, _| this.dragging = true),
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _, _, _| this.dragging = false),
                    )
                    .on_mouse_down_out(cx.listener(|this, _, _, _| this.dragging = false))
                    .on_mouse_move(cx.listener(|this, _, window, _| {
                        if this.dragging {
                            this.dragging = false;
                            window.start_window_move();
                        }
                    }))
                    .on_double_click(|_, window, _| window.zoom_window())
                    .child(img(assets::LOGO).h(px(32.0))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(control(
                        "minimize",
                        "\u{2500}",
                        false,
                        Box::new(|window| window.minimize_window()),
                    ))
                    .child(control(
                        "maximize",
                        "\u{25a1}",
                        false,
                        Box::new(|window| window.zoom_window()),
                    ))
                    .child(control(
                        "close",
                        "\u{2715}",
                        true,
                        Box::new(|window| window.remove_window()),
                    )),
            )
    }

    fn side_nav(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.screen;
        let stale = self.auth.stale;
        let email = self.auth.email.clone().unwrap_or_else(|| "UNKNOWN".to_string());

        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(224.0))
            .border_r_1()
            .border_color(theme::line())
            .bg(theme::panel())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .children(NAV.into_iter().map(|screen| {
                        let active = screen == current;

                        let item = div()
                            .id(SharedString::from(screen.title()))
                            .flex()
                            .items_center()
                            .justify_between()
                            .px_3()
                            .py_2()
                            .cursor_pointer()
                            .child(div().child(screen.title()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme::ash())
                                    .child(screen.shortcut()),
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.navigate(screen, window, cx)
                            }));

                        if active {
                            return item.bg(theme::amber_wash()).text_color(theme::amber());
                        }

                        item.text_color(theme::ash())
                            .hover(|style| style.bg(theme::raised()).text_color(theme::bone()))
                    })),
            )
            .child(
                div()
                    .mt_auto()
                    .flex()
                    .items_center()
                    .gap_2()
                    .bg(theme::raised())
                    .px_2()
                    .py_2()
                    .child(
                        div()
                            .flex_none()
                            .w(px(24.0))
                            .h(px(24.0))
                            .bg(if stale { theme::amber() } else { theme::teal() }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(div().truncate().text_sm().text_color(theme::bone()).child(email))
                            .child(
                                div()
                                    .id("sign-out")
                                    .text_xs()
                                    .text_color(theme::amber())
                                    .cursor_pointer()
                                    .hover(|style| style.text_color(theme::amber_lit()))
                                    .child("SIGN OUT")
                                    .on_click(cx.listener(|this, _, _, cx| this.sign_out(cx))),
                            )
                            .children(stale.then(|| {
                                div()
                                    .text_xs()
                                    .text_color(theme::crimson())
                                    .child("OFFLINE. NO AUTH!")
                            })),
                    ),
            )
    }

    fn status_bar(&self) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(28.0))
            .border_t_1()
            .border_color(theme::line())
            .bg(theme::panel())
            .px_3()
            .text_xs()
            .text_color(theme::ash())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .text_color(theme::amber())
                            .child(concat!("FERROSA ", env!("CARGO_PKG_VERSION"))),
                    )
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(8.0)).h(px(8.0)).bg(theme::teal()))
                    .child("CENTRAL AUTH"),
            )
    }

    fn screen_body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        match self.screen {
            Screen::Play => match &self.play {
                Some(play) => play.clone().into_any_element(),
                None => div().into_any_element(),
            },

            Screen::Hosting => match &self.hosting {
                Some(hosting) => hosting.clone().into_any_element(),
                None => div().into_any_element(),
            },

            other => {
                let _ = cx;

                div()
                    .p_4()
                    .child(ui::panel(
                        other.title(),
                        Some("NOT IMPLEMENTED".to_string()),
                        div().text_sm().text_color(theme::ash()).child(other.note()),
                    ))
                    .into_any_element()
            }
        }
    }
}

impl Render for Launcher {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shell = div()
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &GoPlay, window, cx| {
                this.navigate(Screen::Play, window, cx)
            }))
            .on_action(cx.listener(|this, _: &GoHosting, window, cx| {
                this.navigate(Screen::Hosting, window, cx)
            }))
            .on_action(cx.listener(|this, _: &GoOptions, window, cx| {
                this.navigate(Screen::Options, window, cx)
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::void())
            .text_color(theme::bone())
            .font_family(assets::DOS)
            .text_size(px(16.0))
            .child(self.title_bar(cx));

        if self.booting {
            return shell.child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .text_color(theme::ash())
                    .child("VERIFYING SESSION"),
            );
        }

        if !self.auth.signed_in {
            return shell.child(div().flex_1().min_h_0().child(self.login.clone()));
        }

        shell
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.side_nav(cx))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .child(self.screen_body(cx)),
                    ),
            )
            .child(self.status_bar())
    }
}
