use crate::api::{self, ServerListing};
use crate::download::{self, Installed, Manifest, Progress};
use crate::{rt, theme, ui};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Window, div, px};

pub struct Play {
    servers: Vec<ServerListing>,
    installed: Installed,
    manifest: Option<Manifest>,
    selected: Option<String>,
    progress: Option<Progress>,
    fault: Option<String>,
    querying: bool,
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / 1048576.0)
}

fn describe(progress: &Progress) -> String {
    match progress {
        Progress::Downloading { received, total } => {
            format!("{} / {} MB", megabytes(*received), megabytes(*total))
        }

        Progress::Verifying => "VERIFYING HASH".to_string(),
        Progress::Extracting => "EXTRACTING".to_string(),
        Progress::Done => "COMPLETE".to_string(),
    }
}

fn percent(progress: Option<&Progress>) -> f32 {
    match progress {
        Some(Progress::Downloading { received, total }) if *total > 0 => {
            (*received as f32 / *total as f32) * 100.0
        }

        Some(Progress::Downloading { .. }) => 0.0,
        Some(_) => 100.0,
        None => 0.0,
    }
}

fn seen_tone(stale_for: u32) -> gpui_kit::Hsla {
    if stale_for < 30 {
        return theme::teal();
    }

    if stale_for < 60 {
        return theme::amber();
    }

    theme::crimson()
}

impl Play {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut play = Self {
            servers: Vec::new(),
            installed: Installed::default(),
            manifest: None,
            selected: None,
            progress: None,
            fault: None,
            querying: false,
        };

        play.refresh(cx);

        play
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.querying = true;
        self.fault = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let loaded = rt::run(async {
                tokio::join!(api::fetch_servers(), download::client_manifest())
            })
            .await;

            let installed = download::client_installed();

            let _ = this.update(cx, |this, cx| {
                this.querying = false;
                this.installed = installed;
                this.manifest = loaded.1.ok();

                match loaded.0 {
                    Ok(servers) => this.servers = servers,
                    Err(error) => this.fault = Some(error.explain()),
                }

                cx.notify();
            });
        })
        .detach();
    }

    fn install(&mut self, cx: &mut Context<Self>) {
        self.fault = None;
        self.progress = Some(Progress::Downloading {
            received: 0,
            total: self.manifest.as_ref().map(|manifest| manifest.size).unwrap_or(0),
        });
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
            let install = rt::detach(download::install_client(tx));

            while let Some(progress) = rx.recv().await {
                let pushed = this.update(cx, |this, cx| {
                    this.progress = Some(progress);
                    cx.notify();
                });

                if pushed.is_err() {
                    return;
                }
            }

            let result = install.await;

            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(Ok(installed)) => this.installed = installed,
                    Ok(Err(error)) => {
                        this.progress = None;
                        this.fault = Some(error.explain());
                    }
                    Err(_) => {
                        this.progress = None;
                        this.fault = Some("THE INSTALLER STOPPED UNEXPECTEDLY.".to_string());
                    }
                }

                cx.notify();
            });
        })
        .detach();
    }

    fn target(&self) -> Option<&ServerListing> {
        let selected = self.selected.as_deref()?;

        self.servers.iter().find(|server| server.key() == selected)
    }

    fn server_rows(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.selected.clone();

        div()
            .id("server-rows")
            .flex()
            .flex_col()
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .children(self.servers.iter().map(|server| {
                let key = server.key();
                let active = selected.as_deref() == Some(key.as_str());
                let pick = key.clone();

                let row = div()
                    .id(gpui_kit::SharedString::from(key.clone()))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_1()
                    .py_1()
                    .text_sm()
                    .cursor_pointer()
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
                                    .child(if server.password { "\u{25a0}" } else { "\u{25a1}" }),
                            )
                            .child(div().min_w_0().truncate().child(server.name.clone())),
                    )
                    .child(
                        div()
                            .w(px(112.0))
                            .flex_none()
                            .text_color(theme::ash())
                            .child(server.client_mode.to_uppercase()),
                    )
                    .child(
                        div()
                            .w(px(96.0))
                            .flex_none()
                            .truncate()
                            .text_color(theme::ash())
                            .child(server.map.clone()),
                    )
                    .child(
                        div()
                            .w(px(80.0))
                            .flex_none()
                            .child(format!("{}/{}", server.players, server.max_players)),
                    )
                    .child(
                        div()
                            .w(px(64.0))
                            .flex_none()
                            .text_color(seen_tone(server.stale_for))
                            .child(format!("{}s", server.stale_for)),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected = Some(pick.clone());
                        cx.notify();
                    }));

                if active {
                    return row.bg(theme::amber_wash()).text_color(theme::amber());
                }

                row.hover(|style| style.bg(theme::raised()))
            }))
    }
}

impl Render for Play {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let outdated = match (&self.manifest, &self.installed.version) {
            (Some(manifest), Some(installed)) => &manifest.version != installed,
            _ => false,
        };

        let missing = self.installed.version.is_none();
        let installing = matches!(self.progress, Some(ref progress) if !matches!(progress, Progress::Done));
        let target = self.target().map(|server| server.key());

        let (action, blocked) = if missing || outdated {
            let label = if outdated { "UPDATE" } else { "INSTALL" };

            (label, self.manifest.is_none())
        } else {
            ("CONNECT", target.is_none())
        };

        let header = div()
            .flex()
            .items_center()
            .gap_2()
            .border_b_1()
            .border_color(theme::line())
            .pb_2()
            .text_xs()
            .text_color(theme::ash())
            .child(div().flex_1().min_w_0().child(ui::spaced("NAME")))
            .child(div().w(px(112.0)).flex_none().child(ui::spaced("MODE")))
            .child(div().w(px(96.0)).flex_none().child(ui::spaced("MAP")))
            .child(div().w(px(80.0)).flex_none().child(ui::spaced("PLAYERS")))
            .child(div().w(px(64.0)).flex_none().child(ui::spaced("SEEN")));

        let browser = div()
            .flex()
            .flex_col()
            .min_h_0()
            .flex_1()
            .child(header)
            .when(self.servers.is_empty(), |body| {
                body.child(
                    div()
                        .mt_3()
                        .text_sm()
                        .text_color(theme::ash())
                        .child("NO SERVERS REPORTING"),
                )
            })
            .child(self.server_rows(cx));

        let status = div()
            .flex()
            .flex_col()
            .child(ui::field(
                "INSTALLED",
                self.installed.version.clone().unwrap_or_else(|| "NONE".to_string()),
                if self.installed.version.is_some() { theme::bone() } else { theme::ash() },
            ))
            .child(ui::field(
                "AVAILABLE",
                self.manifest
                    .as_ref()
                    .map(|manifest| manifest.version.clone())
                    .unwrap_or_else(|| "UNKNOWN".to_string()),
                if outdated || missing { theme::amber() } else { theme::ash() },
            ))
            .child(ui::field(
                "TARGET",
                target.clone().unwrap_or_else(|| "NONE SELECTED".to_string()),
                if target.is_some() { theme::bone() } else { theme::ash() },
            ))
            .child(
                div()
                    .mt_3()
                    .flex()
                    .items_center()
                    .gap_3()
                    .overflow_hidden()
                    .child(ui::meter(percent(self.progress.as_ref()), 32))
                    .child(match (&self.fault, &self.progress) {
                        (Some(fault), _) => div().flex_none().text_xs().text_color(theme::crimson()).child(fault.clone()),
                        (None, Some(progress)) => {
                            div().flex_none().text_xs().text_color(theme::ash()).child(describe(progress))
                        }
                        (None, None) => div().flex_none().text_xs().text_color(theme::ash()).child("IDLE"),
                    }),
            );

        div()
            .size_full()
            .flex()
            .flex_col()
            .min_h_0()
            .gap_3()
            .p_4()
            .child(
                ui::panel(
                    "SERVER BROWSER",
                    Some(if self.querying {
                        "QUERYING".to_string()
                    } else {
                        format!("{} LISTED", self.servers.len())
                    }),
                    browser,
                )
                .min_h_0()
                .flex_1(),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_4()
                    .child(ui::panel("CLIENT STATUS", Some("LOCAL".to_string()), status).flex_1().min_w_0())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .justify_end()
                            .gap_2()
                            .child(ui::action_button(
                                "refresh",
                                "REFRESH",
                                false,
                                self.querying || installing,
                                cx.listener(|this, _, _, cx| this.refresh(cx)),
                            ))
                            .child(
                                ui::action_button(
                                    "launch",
                                    if installing { "WORKING" } else { action },
                                    true,
                                    blocked || installing,
                                    cx.listener(move |this, _, _, cx| {
                                        if missing || outdated {
                                            this.install(cx);
                                        }
                                    }),
                                )
                                .h(px(56.0))
                                .px_10()
                                .text_xl(),
                            ),
                    ),
            )
    }
}
