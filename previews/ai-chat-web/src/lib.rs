//! Runs the ai-chat block in a browser canvas, answered by the sample model.
//!
//! Build with `scripts/build-web.sh ai-chat-web`. Works like the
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
        use ai_chat::{AiChat, demo};
        use gpui_kit::component::{Theme, TitleBar};
        use gpui_kit::{AppContext as _, TaskExt as _};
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
            ai_chat::init(cx);
            // Follow the browser's light or dark setting, as the site does.
            Theme::change(cx.window_appearance(), None, cx);
            gpui_kit::open_window(TitleBar::window_options(), cx, |window, cx| {
                window
                    .observe_window_appearance(|window, cx| {
                        Theme::sync_system_appearance(Some(window), cx)
                    })
                    .detach();
                let chat = cx.new(|cx| AiChat::new(window, cx));
                demo::connect_sample_model(&chat, cx);
                chat
            })
            .detach_and_log_err(cx);
        });
        APP.with(|app| *app.borrow_mut() = Some(handle));
    }
    #[cfg(not(target_family = "wasm"))]
    let _ = asset_origin;
}
