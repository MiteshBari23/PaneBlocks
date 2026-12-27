#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use file_explorer::{ExplorerEvent, FileExplorer, sample_files};
use gpui_kit::component::TitleBar;
use gpui_kit::{AppContext as _, TaskExt as _, WindowBounds, WindowOptions, px, size};

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            file_explorer::init(cx);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, size(px(900.), px(640.)), cx)),
                window_min_size: Some(size(px(600.), px(400.))),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                let view = cx.new(|cx| {
                    FileExplorer::new(sample_files(), &["Home", "Documents"], window, cx)
                });
                // Connect your own logic here: open, rename and delete real files.
                cx.subscribe(&view, |_, event: &ExplorerEvent, _| println!("{event:?}"))
                    .detach();
                view
            })
            .detach_and_log_err(cx);
        });
}
