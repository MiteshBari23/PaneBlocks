//! Runs the notification-centre block in a browser canvas, with the demo buttons.
//!
//! Build with `scripts/build-web.sh notification-centre-web`. Works like the
//! settings-window preview: an embedded font, icons fetched from `/assets/icons`.

use wasm_bindgen::prelude::*;

#[cfg(target_family = "wasm")]
thread_local! {
    // The app stops if this handle is dropped.
    static APP: std::cell::RefCell<Option<gpui_kit::ApplicationHandle>> =
        const { std::cell::RefCell::new(None) };
}

#[wasm_bindgen]
pub fn run(asset_origin: String) {
    #[cfg(target_family = "wasm")]
    {
        use gpui_kit::component::{Theme, TitleBar};
        use gpui_kit::{AppContext as _, TaskExt as _};
        use notification_centre::{NotificationCentre, demo::DemoApp};
        use std::borrow::Cow;

        gpui_kit::platform::web_init();
        let app = gpui_kit::platform::single_threaded_web()
            .with_assets(gpui_kit::assets::Assets::new(asset_origin));
        let handle = app.run_embedded(|cx| {
            // The same font as the settings-window preview; see the note there.
            let font = include_bytes!("../../settings-window-web/fonts/IBMPlexSans-Regular.ttf");
            cx.text_system()
                .add_fonts(vec![Cow::Borrowed(font.as_slice())])
                .expect("load font");
            gpui_kit::init(cx);
            notification_centre::init(cx);
            // Follow the browser's light or dark setting, as the site does.
            Theme::change(cx.window_appearance(), None, cx);
            gpui_kit::open_window(TitleBar::window_options(), cx, |window, cx| {
                window
                    .observe_window_appearance(|window, cx| {
                        Theme::sync_system_appearance(Some(window), cx)
                    })
                    .detach();
                let centre = cx.new(|cx| NotificationCentre::new(window, cx));
                let app = cx.new(|_| DemoApp::new(centre.downgrade()));
                centre.update(cx, |centre, cx| centre.set_content(app, cx));
                centre
            })
            .detach_and_log_err(cx);
        });
        APP.with(|app| *app.borrow_mut() = Some(handle));
    }
    #[cfg(not(target_family = "wasm"))]
    let _ = asset_origin;
}
