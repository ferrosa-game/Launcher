#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod app;
mod assets;
mod auth;
mod download;
mod keys;
mod rt;
mod screens;
mod theme;
mod ui;

use app::{GoHosting, GoMods, GoNews, GoOptions, GoPlay, Launcher};
use gpui_kit::prelude::*;
use gpui_kit::{
    Bounds, KeyBinding, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};

fn main() {
    let _ = dotenvy::dotenv();

    gpui_kit::application()
        .with_assets(assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);

            cx.text_system()
                .add_fonts(assets::fonts())
                .expect("failed to load the launcher fonts");

            let loaded = cx.text_system().all_font_names();

            for family in assets::FAMILIES {
                if !loaded.iter().any(|name| name == family) {
                    eprintln!("[Fonts] {family:?} did not register, text will fall back");
                }
            }

            cx.bind_keys([
                KeyBinding::new("f1", GoPlay, None),
                KeyBinding::new("f2", GoHosting, None),
                KeyBinding::new("f3", GoMods, None),
                KeyBinding::new("f4", GoNews, None),
                KeyBinding::new("f5", GoOptions, None),
            ]);

            let bounds = Bounds::centered(None, size(px(1440.0), px(900.0)), cx);

            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Ferrosa Launcher".into()),
                        appears_transparent: true,
                        traffic_light_position: None,
                    }),
                    window_min_size: Some(size(px(960.0), px(640.0))),
                    app_id: Some("com.playferrosa.launcher".to_string()),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| Launcher::new(window, cx)),
            )
            .expect("failed to open the launcher window");

            cx.activate(true);
        });
}
