#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use ai_chat::{AiChat, ChatEvent, demo};
use gpui_kit::component::TitleBar;
use gpui_kit::{AppContext as _, TaskExt as _, WindowBounds, WindowOptions, px, size};

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            ai_chat::init(cx);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, size(px(1000.), px(700.)), cx)),
                window_min_size: Some(size(px(480.), px(420.))),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                let chat = cx.new(|cx| AiChat::new(window, cx));
                // Connect your own model here. The sample one answers with canned text.
                demo::connect_sample_model(&chat, cx);
                cx.subscribe(&chat, |_, event: &ChatEvent, _| println!("{event:?}"))
                    .detach();
                chat
            })
            .detach_and_log_err(cx);
        });
}
