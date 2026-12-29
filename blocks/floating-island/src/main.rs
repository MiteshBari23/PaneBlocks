#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use floating_island::{Activity, Alert, FloatingIsland, IslandEvent};
use gpui_kit::component::{
    ActiveTheme as _, StyledExt as _, Theme,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Pixels, Render,
    Styled as _, Task, TaskExt as _, Window, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, div, point, px, size,
};

/// Wide enough for the largest card and the bubble beside the pill.
const WIDTH: Pixels = px(420.);

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            let island_window = open_island_window(cx);

            cx.spawn(async move |cx| {
                let Ok(island) = island_window.await.and_then(|window| window.entity(cx)) else {
                    return;
                };
                // Demo controls in an ordinary window: they stand in for your app.
                cx.update(|cx| {
                    let bounds = WindowBounds::centered(None, size(px(380.), px(240.)), cx);
                    let options = WindowOptions {
                        window_bounds: Some(bounds),
                        ..Default::default()
                    };
                    gpui_kit::open_window(options, cx, move |window, cx| {
                        // The island has no taskbar button, so closing the controls quits.
                        window.on_window_should_close(cx, |_, cx| {
                            cx.quit();
                            true
                        });
                        cx.new(|_| DemoControls { island })
                    })
                    .detach_and_log_err(cx);
                });
            })
            .detach();
        });
}

/// A transparent, always-on-top window at the top centre of the primary
/// display that never takes focus. It's hidden while the island is.
fn open_island_window(cx: &mut App) -> Task<gpui_kit::Result<WindowHandle<FloatingIsland>>> {
    let origin = cx
        .primary_display()
        .map(|display| {
            let screen = display.bounds();
            point(screen.center().x - WIDTH / 2., screen.origin.y)
        })
        .unwrap_or_default();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            origin,
            size(WIDTH, px(200.)),
        ))),
        titlebar: None,
        // Above every app, no taskbar button, and it doesn't take focus when shown.
        kind: WindowKind::PopUp,
        focus: false,
        is_movable: false,
        is_resizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    // Not gpui_kit::open_window: its root paints an opaque background.
    cx.open_window(options, |window, cx| {
        #[cfg(target_os = "windows")]
        remove_window_shadow(window);
        Theme::sync_system_appearance(Some(window), cx);
        window
            .observe_window_appearance(|window, cx| Theme::sync_system_appearance(Some(window), cx))
            .detach();

        let island = cx.new(|cx| {
            let mut island = FloatingIsland::new(window, cx);
            island.start_sample_feed(cx);
            island
        });
        // The window follows the island: as tall as it needs, hidden when it's gone.
        // Starts hidden: nothing to show yet.
        fit_window(window, None, cx);
        let mut fitted = Some(None);
        window
            .observe(&island, cx, move |island, window, cx| {
                let height = island.read(cx).window_height();
                if fitted != Some(height) {
                    fitted = Some(height);
                    fit_window(window, height, cx);
                }
            })
            .detach();
        // Connect your own logic here: pause the real timer, end the real call.
        cx.subscribe(&island, |_, event: &IslandEvent, _| println!("{event:?}"))
            .detach();
        island
    })
}

type Demo = fn(&mut FloatingIsland, &mut Context<FloatingIsland>);

/// Each button is something your app would send to the island.
const DEMOS: [(&str, Demo); 7] = [
    ("Timer 30 s", |island, cx| {
        let timer = Activity::Timer {
            seconds_left: 30,
            running: true,
        };
        island.show("tea", timer, cx)
    }),
    ("Music", |island, cx| {
        let music = Activity::Music {
            title: "Night Drive".into(),
            artist: "Sample Artist".into(),
            position: 0,
            length: 214,
            playing: true,
        };
        island.show("player", music, cx)
    }),
    ("Download", |island, cx| {
        let download = Activity::Download {
            name: "design-assets.zip".into(),
            percent: 0,
        };
        island.show("assets", download, cx)
    }),
    ("Incoming call", |island, cx| {
        let call = Alert::IncomingCall {
            name: "Alex Kim".into(),
        };
        island.alert("call-1", call, cx)
    }),
    ("Message", |island, cx| {
        let message = Alert::Message {
            from: "Sam".into(),
            text: "Lunch at one?".into(),
        };
        island.alert("msg-1", message, cx)
    }),
    ("Charging", |island, cx| {
        island.alert("battery", Alert::Charging { percent: 80 }, cx)
    }),
    ("Clear all", |island, cx| island.clear(cx)),
];

struct DemoControls {
    island: Entity<FloatingIsland>,
}

impl Render for DemoControls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        v_flex()
            .size_full()
            .p_4()
            .gap_3()
            .bg(theme.background)
            .child(div().font_semibold().child("Floating island demo"))
            .child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child("Each button is an event from your app. Click the island to open it."),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .children(DEMOS.iter().enumerate().map(|(i, &(label, run))| {
                        let island = self.island.clone();
                        Button::new(i)
                            .label(label)
                            .when(label == "Clear all", |button| button.danger())
                            .on_click(move |_, _, cx| island.update(cx, run))
                    })),
            )
    }
}

/// Resizes the island window, or hides it. GPUI's own `window.resize` would
/// bring the window forward and can take focus on Windows, so this uses Win32.
#[cfg(target_os = "windows")]
fn fit_window(window: &mut Window, height: Option<Pixels>, cx: &mut App) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowPos, ShowWindow,
    };

    let Some(hwnd) = hwnd(window) else {
        return;
    };
    let scale = window.scale_factor();
    let device = move |length: Pixels| (length.as_f32() * scale).round() as i32;
    // Later, not now: Windows handles these calls by sending the window messages GPUI is busy with.
    cx.foreground_executor()
        .spawn(async move {
            // Best effort: if a call fails, the window keeps its last size.
            unsafe {
                match height {
                    None => {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                    Some(height) => {
                        let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW;
                        let _ =
                            SetWindowPos(hwnd, None, 0, 0, device(WIDTH), device(height), flags);
                    }
                }
            }
        })
        .detach();
}

// shortcut: untested on macOS and Linux, and a 1 px strip stays when hidden; check there before release.
#[cfg(not(target_os = "windows"))]
fn fit_window(window: &mut Window, height: Option<Pixels>, _: &mut App) {
    window.resize(size(WIDTH, height.unwrap_or(px(1.))));
}

#[cfg(target_os = "windows")]
fn hwnd(window: &Window) -> Option<windows::Win32::Foundation::HWND> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => {
            Some(windows::Win32::Foundation::HWND(handle.hwnd.get() as _))
        }
        _ => None,
    }
}

/// Windows draws a shadow around the whole window, transparent parts included.
#[cfg(target_os = "windows")]
fn remove_window_shadow(window: &Window) {
    use windows::Win32::Graphics::Dwm::{
        DWMNCRP_DISABLED, DWMWA_NCRENDERING_POLICY, DwmSetWindowAttribute,
    };

    let Some(hwnd) = hwnd(window) else {
        return;
    };
    let policy = DWMNCRP_DISABLED;
    // Best effort: if it fails, the window still works, with a shadow.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            (&raw const policy).cast(),
            size_of_val(&policy) as u32,
        )
    };
}
