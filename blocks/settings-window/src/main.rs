#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui_kit::component::TitleBar;
use gpui_kit::{AppContext as _, TaskExt as _, WindowBounds, WindowOptions, px, size};
use settings_window::{AppSettings, SettingsEvent, SettingsWindow};

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            settings_window::init(cx);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, size(px(900.), px(640.)), cx)),
                window_min_size: Some(size(px(480.), px(400.))),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                let view = cx.new(|cx| SettingsWindow::new(AppSettings::default(), window, cx));
                // Connect your own logic here, such as writing a config file.
                cx.subscribe(&view, |_, event: &SettingsEvent, _| {
                    let SettingsEvent::Changed(settings) = event;
                    println!("{settings:?}");
                })
                .detach();
                view
            })
            .detach_and_log_err(cx);
        });
}
