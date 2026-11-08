use crate::keys::{self, CreatedKey, ServerlistKey};
use crate::{rt, theme, ui};
use gpui_kit::base::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{ClipboardItem, Context, Entity, Window, div, px};

pub struct Hosting {
    keys: Vec<ServerlistKey>,
    label: Entity<InputState>,
    issued: Option<CreatedKey>,
    copied: bool,
    busy: bool,
    fault: Option<String>,
}

impl Hosting {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let label = cx.new(|cx| InputState::new(window, cx).placeholder("LABEL, e.g. EU NETWORK"));

        cx.subscribe(&label, |this, _, event: &InputEvent, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.create(cx);
            }
        })
        .detach();

        let mut hosting = Self {
            keys: Vec::new(),
            label,
            issued: None,
            copied: false,
            busy: false,
            fault: None,
        };

        hosting.refresh(cx);

        hosting
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = rt::run(keys::serverlist_keys()).await;

            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(keys) => this.keys = keys,
                    Err(error) => this.fault = Some(error.explain()),
                }

                cx.notify();
            });
        })
        .detach();
    }

    fn create(&mut self, cx: &mut Context<Self>) {
        let label = self.label.read(cx).value().trim().to_string();

        if self.busy || label.is_empty() {
            return;
        }

        self.busy = true;
        self.fault = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = rt::run(keys::create_serverlist_key(label)).await;

            let _ = this.update(cx, |this, cx| {
                this.busy = false;

                match result {
                    Ok(created) => {
                        this.issued = Some(created);
                        this.copied = false;
                        this.refresh(cx);
                    }
                    Err(error) => this.fault = Some(error.explain()),
                }

                cx.notify();
            });
        })
        .detach();
    }

    fn revoke(&mut self, id: String, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }

        self.busy = true;
        self.fault = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = rt::run(keys::revoke_serverlist_key(id)).await;

            let _ = this.update(cx, |this, cx| {
                this.busy = false;

                match result {
                    Ok(()) => this.refresh(cx),
                    Err(error) => this.fault = Some(error.explain()),
                }

                cx.notify();
            });
        })
        .detach();
    }

    fn issued_panel(&self, created: CreatedKey, cx: &mut Context<Self>) -> impl IntoElement {
        let token = created.token.clone();
        let copied = self.copied;

        let body = div()
            .flex()
            .flex_col()
            .child(
                div()
                    .mb_3()
                    .text_xs()
                    .text_color(theme::amber())
                    .child("COPY THIS NOW. IT IS NOT STORED IN READABLE FORM AND CANNOT BE SHOWN AGAIN."),
            )
            .child(
                div()
                    .mb_3()
                    .border_1()
                    .border_color(theme::line())
                    .bg(theme::void())
                    .px_3()
                    .py_2()
                    .text_sm()
                    .text_color(theme::bone())
                    .child(created.token.clone()),
            )
            .child(
                div()
                    .mb_3()
                    .text_xs()
                    .text_color(theme::ash())
                    .child("PUT IT IN THE SERVER'S config.toml AS master_key, THEN RESTART THE SERVER."),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(ui::action_button(
                        "copy-key",
                        if copied { "COPIED" } else { "COPY" },
                        true,
                        false,
                        cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(token.clone()));
                            this.copied = true;
                            cx.notify();
                        }),
                    ))
                    .child(ui::action_button(
                        "dismiss-key",
                        "DISMISS",
                        false,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.issued = None;
                            cx.notify();
                        }),
                    )),
            );

        ui::panel("KEY ISSUED", Some("SHOWN ONCE".to_string()), body)
    }

    fn key_rows(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("key-rows")
            .flex()
            .flex_col()
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .children(self.keys.iter().map(|key| {
                let revoked = key.revoked_at.is_some();
                let id = key.id.clone();
                let busy = self.busy;

                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_b_1()
                    .border_color(theme::line())
                    .px_1()
                    .py_2()
                    .text_sm()
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .gap_2()
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(theme::amber_dim())
                                    .child(if revoked { "\u{25a1}" } else { "\u{25a0}" }),
                            )
                            .child(
                                div().min_w_0().truncate().child(
                                    key.label.clone().unwrap_or_else(|| "UNLABELLED".to_string()),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .w(px(112.0))
                            .flex_none()
                            .text_color(theme::ash())
                            .child(key.created_at.chars().take(10).collect::<String>()),
                    )
                    .child(
                        div()
                            .w(px(96.0))
                            .flex_none()
                            .text_color(if revoked { theme::crimson() } else { theme::teal() })
                            .child(if revoked {
                                "REVOKED".to_string()
                            } else {
                                format!("{} LIVE", key.servers)
                            }),
                    )
                    .child(
                        div()
                            .w(px(96.0))
                            .flex_none()
                            .children((!revoked).then(|| {
                                div()
                                    .id(gpui_kit::SharedString::from(format!("revoke-{id}")))
                                    .text_xs()
                                    .text_color(if busy { theme::line() } else { theme::ash() })
                                    .cursor_pointer()
                                    .hover(|style| style.text_color(theme::crimson()))
                                    .child(ui::spaced("REVOKE"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.revoke(id.clone(), cx);
                                    }))
                            })),
                    )
            }))
    }
}

impl Render for Hosting {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.keys.iter().filter(|key| key.revoked_at.is_none()).count();
        let empty = self.keys.is_empty();
        let busy = self.busy;
        let blank = self.label.read(cx).value().trim().is_empty();

        let body = div()
            .flex()
            .flex_col()
            .min_h_0()
            .flex_1()
            .child(
                div()
                    .mb_3()
                    .text_xs()
                    .text_color(theme::ash())
                    .child("A KEY LETS ONE ACCOUNT PUBLISH SERVERS TO THE BROWSER. ONE KEY CAN CARRY A WHOLE NETWORK."),
            )
            .child(
                div()
                    .mb_3()
                    .flex()
                    .gap_2()
                    .child(ui::text_frame(false).flex_1().min_w_0().child(Input::new(&self.label)))
                    .child(ui::action_button(
                        "issue-key",
                        "ISSUE KEY",
                        true,
                        busy || blank,
                        cx.listener(|this, _, _, cx| this.create(cx)),
                    )),
            )
            .children(self.fault.clone().map(|fault| div().mb_2().child(ui::fault(fault))))
            .when(empty, |body| {
                body.child(
                    div()
                        .text_sm()
                        .text_color(theme::ash())
                        .child("NO KEYS ISSUED"),
                )
            })
            .child(self.key_rows(cx));

        div()
            .size_full()
            .flex()
            .flex_col()
            .min_h_0()
            .gap_3()
            .p_4()
            .children(self.issued.clone().map(|created| self.issued_panel(created, cx)))
            .child(
                ui::panel("SERVERLIST KEYS", Some(format!("{active} ACTIVE")), body)
                    .min_h_0()
                    .flex_1(),
            )
    }
}
