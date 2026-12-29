#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui_kit::component::TitleBar;
use gpui_kit::{AppContext as _, TaskExt as _, WindowBounds, WindowOptions, px, size};
use notification_centre::{CentreEvent, NotificationCentre, demo::DemoApp};

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            notification_centre::init(cx);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, size(px(1000.), px(700.)), cx)),
                window_min_size: Some(size(px(420.), px(400.))),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                let centre = cx.new(|cx| NotificationCentre::new(window, cx));
                // Your own view goes here. The demo one has buttons that send notifications.
                let app = cx.new(|_| DemoApp::new(centre.downgrade()));
                centre.update(cx, |centre, cx| centre.set_content(app, cx));
                cx.subscribe(&centre, |_, event: &CentreEvent, _| println!("{event:?}"))
                    .detach();
                centre
            })
            .detach_and_log_err(cx);
        });
}
