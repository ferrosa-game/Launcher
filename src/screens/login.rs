use crate::auth::{self, AuthState};
use crate::{assets, rt, theme, ui};
use gpui_kit::base::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, EventEmitter, Window, div, img, px};

pub enum LoginEvent {
    Authenticated(AuthState),
}

pub struct Login {
    email: Entity<InputState>,
    code: Entity<InputState>,
    sent: bool,
    busy: bool,
    fault: Option<String>,
}

impl EventEmitter<LoginEvent> for Login {}

impl Login {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let email = cx.new(|cx| InputState::new(window, cx).placeholder("operative@domain"));
        let code = cx.new(|cx| InputState::new(window, cx).placeholder("000000"));

        cx.subscribe(&email, |this, _, event: &InputEvent, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.submit(cx);
            }
        })
        .detach();

        cx.subscribe(&code, |this, _, event: &InputEvent, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.submit(cx);
            }
        })
        .detach();

        email.update(cx, |state, cx| state.focus(window, cx));

        Self { email, code, sent: false, busy: false, fault: None }
    }

    fn address(&self, cx: &Context<Self>) -> String {
        self.email.read(cx).value().trim().to_lowercase()
    }

    fn digits(&self, cx: &Context<Self>) -> String {
        self.code
            .read(cx)
            .value()
            .chars()
            .filter(|glyph| glyph.is_ascii_digit())
            .collect()
    }

    fn ready(&self, cx: &Context<Self>) -> bool {
        if self.sent {
            return self.digits(cx).len() == 6;
        }

        self.address(cx).contains('@')
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.busy || !self.ready(cx) {
            return;
        }

        self.busy = true;
        self.fault = None;
        cx.notify();

        if self.sent {
            let email = self.address(cx);
            let code = self.digits(cx).parse::<u32>().unwrap_or(0);

            cx.spawn(async move |this, cx| {
                let result = rt::run(auth::verify(email, code)).await;

                let _ = this.update(cx, |this, cx| {
                    this.busy = false;

                    match result {
                        Ok(state) => cx.emit(LoginEvent::Authenticated(state)),
                        Err(error) => this.fault = Some(error.explain()),
                    }

                    cx.notify();
                });
            })
            .detach();

            return;
        }

        let email = self.address(cx);

        cx.spawn(async move |this, cx| {
            let result = rt::run(auth::request_code(email)).await;

            let _ = this.update(cx, |this, cx| {
                this.busy = false;

                match result {
                    Ok(()) => this.sent = true,
                    Err(error) => {
                        this.fault = Some(match error.status {
                            Some(400) => "THAT DOMAIN HAS NO MAIL SERVER.".to_string(),
                            _ => error.explain(),
                        })
                    }
                }

                cx.notify();
            });
        })
        .detach();
    }

    fn restart(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sent = false;
        self.fault = None;
        self.code.update(cx, |state, cx| state.set_value("", window, cx));
        self.email.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }
}

impl Render for Login {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sent = self.sent;
        let busy = self.busy;
        let ready = self.ready(cx);

        let step = if sent { "STEP 2 OF 2" } else { "STEP 1 OF 2" };

        let action = if busy {
            "WORKING"
        } else if sent {
            "AUTHENTICATE"
        } else {
            "REQUEST CODE"
        };

        let body = div()
            .flex()
            .flex_col()
            .child(ui::label("E-MAIL ADDRESS"))
            .child(
                div()
                    .mt_1()
                    .child(ui::text_frame(!sent).child(Input::new(&self.email))),
            )
            .when(sent, |body| {
                body.child(div().mt_4().child(ui::label("SIX DIGIT CODE"))).child(
                    div()
                        .mt_1()
                        .child(ui::text_frame(true).text_color(theme::amber()).child(Input::new(&self.code))),
                )
            })
            .children(self.fault.clone().map(|fault| div().mt_3().child(ui::fault(fault))))
            .child(
                div().mt_4().child(
                    ui::action_button("submit", action, true, busy || !ready, cx.listener(|this, _, _, cx| this.submit(cx)))
                        .w_full(),
                ),
            )
            .when(sent, |body| {
                body.child(
                    div().mt_3().child(
                        div()
                            .id("restart")
                            .w_full()
                            .text_center()
                            .text_xs()
                            .text_color(theme::ash())
                            .cursor_pointer()
                            .hover(|style| style.text_color(theme::amber()))
                            .child(ui::spaced("USE A DIFFERENT ADDRESS"))
                            .on_click(cx.listener(|this, _, window, cx| this.restart(window, cx))),
                    ),
                )
            })
            .child(
                div()
                    .mt_3()
                    .text_xs()
                    .text_color(theme::ash())
                    .child("A SIX DIGIT CODE WILL BE SENT. NO PASSWORD IS STORED."),
            );

        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p_8()
            .child(
                div()
                    .w(px(448.0))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .mb_6()
                            .flex()
                            .justify_center()
                            .child(img(assets::LOGO).h(px(72.0))),
                    )
                    .child(ui::panel("IDENTIFY", Some(step.to_string()), body)),
            )
    }
}
