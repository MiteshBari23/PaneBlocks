#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use command_palette::{AppCommand, CommandPaletteApp};
use gpui_kit::component::TitleBar;
use gpui_kit::{AppContext as _, TaskExt as _, WindowBounds, WindowOptions, px, size};

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            command_palette::init(cx);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, size(px(900.), px(640.)), cx)),
                window_min_size: Some(size(px(480.), px(400.))),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                let view = cx.new(|cx| CommandPaletteApp::new(window, cx));
                // Connect your own logic here, such as opening and saving real files.
                cx.subscribe(&view, |_, command: &AppCommand, _| println!("{command:?}"))
                    .detach();
                view
            })
            .detach_and_log_err(cx);
        });
}
