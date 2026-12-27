//! Runs the settings-window block in a browser canvas.
//!
//! Build with `scripts/build-web.sh`. Browsers have no system fonts or icon
//! files for GPUI, so this embeds a font and fetches icons from `/assets/icons`.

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
        use gpui_kit::component::TitleBar;
        use gpui_kit::{AppContext as _, TaskExt as _};
        use settings_window::{AppSettings, SettingsWindow};
        use std::borrow::Cow;

        gpui_kit::platform::web_init();
        let app = gpui_kit::platform::single_threaded_web()
            .with_assets(gpui_kit::assets::Assets::new(asset_origin));
        let handle = app.run_embedded(|cx| {
            // GPUI maps the system UI font to IBM Plex Sans in the browser,
            // and fails to measure text if no such font is loaded.
            let font = include_bytes!("../fonts/IBMPlexSans-Regular.ttf");
            cx.text_system()
                .add_fonts(vec![Cow::Borrowed(font.as_slice())])
                .expect("load font");
            gpui_kit::init(cx);
            settings_window::init(cx);
            gpui_kit::open_window(TitleBar::window_options(), cx, |window, cx| {
                cx.new(|cx| SettingsWindow::new(AppSettings::default(), window, cx))
            })
            .detach_and_log_err(cx);
        });
        APP.with(|app| *app.borrow_mut() = Some(handle));
    }
    #[cfg(not(target_family = "wasm"))]
    let _ = asset_origin;
}
