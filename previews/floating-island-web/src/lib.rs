//! Runs the floating-island block in a browser canvas: the island in a strip
//! that stands for the top of the screen, and the demo controls below it.
//!
//! Build with `scripts/build-web.sh floating-island-web`. Works like the
//! settings-window preview: an embedded font, icons fetched from `/assets/icons`.

use wasm_bindgen::prelude::*;

#[cfg(target_family = "wasm")]
thread_local! {
    // The app stops if this handle is dropped.
    static APP: std::cell::RefCell<Option<gpui_kit::ApplicationHandle>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(target_family = "wasm")]
struct Preview {
    island: gpui_kit::Entity<floating_island::FloatingIsland>,
    controls: gpui_kit::Entity<floating_island::demo::DemoControls>,
}

#[cfg(target_family = "wasm")]
impl gpui_kit::Render for Preview {
    fn render(
        &mut self,
        _: &mut gpui_kit::Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        use gpui_kit::component::{ActiveTheme as _, v_flex};
        use gpui_kit::{ParentElement as _, Styled as _, div, px};

        let theme = cx.theme();
        v_flex()
            .size_full()
            .child(
                // The top of your screen: the island draws itself here.
                div()
                    .h(px(220.))
                    .flex_none()
                    .bg(theme.muted)
                    .border_b_1()
                    .border_color(theme.border)
                    .child(self.island.clone()),
            )
            .child(self.controls.clone())
    }
}

#[wasm_bindgen]
pub fn run(asset_origin: String) {
    #[cfg(target_family = "wasm")]
    {
        use floating_island::{FloatingIsland, demo::DemoControls};
        use gpui_kit::component::Theme;
        use gpui_kit::{AppContext as _, TaskExt as _, WindowOptions};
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
            // Follow the browser's light or dark setting, as the site does.
            Theme::change(cx.window_appearance(), None, cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                window
                    .observe_window_appearance(|window, cx| {
                        Theme::sync_system_appearance(Some(window), cx)
                    })
                    .detach();
                let island = cx.new(|cx| {
                    let mut island = FloatingIsland::new(window, cx);
                    island.start_sample_feed(cx);
                    island
                });
                let controls = cx.new(|_| DemoControls {
                    island: island.clone(),
                });
                cx.new(|_| Preview { island, controls })
            })
            .detach_and_log_err(cx);
        });
        APP.with(|app| *app.borrow_mut() = Some(handle));
    }
    #[cfg(not(target_family = "wasm"))]
    let _ = asset_origin;
}
