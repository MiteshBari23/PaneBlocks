use std::{cell::RefCell, rc::Rc};

use gpui_kit::component::{ActiveTheme as _, TitleBar};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Entity, TestAppContext, WindowBounds, WindowOptions,
    px, size,
};
use settings_window::{AppSettings, Appearance, Page, SettingsEvent, SettingsWindow};

/// The shortcut for `key` with Cmd on macOS and Ctrl elsewhere.
fn key(key: &str) -> String {
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    format!("{modifier}-{key}")
}

type Changes = Rc<RefCell<Vec<AppSettings>>>;

async fn open(
    cx: &mut TestAppContext,
    width: f32,
) -> (AnyWindowHandle, Entity<SettingsWindow>, Changes) {
    let changes = Changes::default();
    let sink = changes.clone();
    let (window, view) = cx
        .update(|cx| {
            gpui_kit::init(cx);
            settings_window::init(cx);
            let bounds = Bounds::new(Default::default(), size(px(width), px(700.)));
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                let view = cx.new(|cx| SettingsWindow::new(AppSettings::default(), window, cx));
                cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
                    let SettingsEvent::Changed(settings) = event;
                    sink.borrow_mut().push(settings.clone());
                })
                .detach();
                view
            })
        })
        .await
        .expect("open window");
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    (window, view, changes)
}

#[gpui_kit::test]
async fn shortcuts_change_page_and_toggle_sidebar(cx: &mut TestAppContext) {
    let (window, view, _) = open(cx, 900.).await;
    cx.update_window(window, |_, window, cx| {
        for (shortcut, page) in [
            (&key("2"), Page::Appearance),
            (&key("3"), Page::Notifications),
            (&key("4"), Page::Account),
            (&key("1"), Page::General),
        ] {
            window.press(shortcut, cx);
            assert_eq!(view.read(cx).page(), page);
        }
        window.press(&key("b"), cx);
        assert!(view.read(cx).is_sidebar_collapsed());
        window.press(&key("b"), cx);
        assert!(!view.read(cx).is_sidebar_collapsed());
    })
    .unwrap();
}

#[gpui_kit::test]
async fn shortcuts_still_work_while_typing(cx: &mut TestAppContext) {
    let (window, view, _) = open(cx, 900.).await;
    cx.update_window(window, |_, window, cx| {
        window.press(&key("4"), cx);
        window.click("email", cx);
        window.press(&key("1"), cx);
        assert_eq!(view.read(cx).page(), Page::General);
        window.press(&key("3"), cx);
        assert_eq!(view.read(cx).page(), Page::Notifications);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn switch_reports_the_change(cx: &mut TestAppContext) {
    let (window, view, changes) = open(cx, 900.).await;
    cx.update_window(window, |_, window, cx| {
        window.click("launch-at-login", cx);
        assert!(view.read(cx).settings().launch_at_login);
    })
    .unwrap();
    assert_eq!(changes.borrow().len(), 1);
    assert!(changes.borrow()[0].launch_at_login);
}

#[gpui_kit::test]
async fn keyboard_alone_can_flip_a_switch(cx: &mut TestAppContext) {
    let (window, view, _) = open(cx, 900.).await;
    cx.update_window(window, |_, window, cx| {
        let mut presses = 0;
        while window.find("launch-at-login").focused() != Some(true) {
            window.press("tab", cx);
            presses += 1;
            assert!(presses < 10, "Tab never reached the first switch");
        }
        window.press("space", cx);
        assert!(view.read(cx).settings().launch_at_login);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn notification_options_follow_the_main_switch(cx: &mut TestAppContext) {
    let (window, view, _) = open(cx, 900.).await;
    cx.update_window(window, |_, window, cx| {
        window.press(&key("3"), cx);
        window.click("notifications", cx);
        assert_eq!(window.find("weekly-summary").disabled(), Some(true));
        window.click("weekly-summary", cx);
        assert!(!view.read(cx).settings().weekly_summary);

        window.click("notifications", cx);
        window.click("weekly-summary", cx);
        assert!(view.read(cx).settings().weekly_summary);
    })
    .unwrap();
}

#[gpui_kit::test]
async fn theme_and_text_size_apply_to_the_app(cx: &mut TestAppContext) {
    let (window, view, _) = open(cx, 900.).await;
    cx.update_window(window, |_, window, cx| {
        window.press(&key("2"), cx);
        for (label, dark) in [("Dark", true), ("Light", false), ("Dark", true)] {
            let position = window.find_by_label(label).bounds().center();
            click_position(window, position, cx);
            assert_eq!(cx.theme().is_dark(), dark, "{label}");
        }
        assert_eq!(view.read(cx).settings().appearance, Appearance::Dark);

        let position = window.find_by_label("Large").bounds().center();
        click_position(window, position, cx);
        assert_eq!(cx.theme().font_size, px(18.));
        assert!(cx.theme().is_dark(), "text size must not reset the theme");
    })
    .unwrap();
}

#[gpui_kit::test]
async fn account_saves_only_valid_changes(cx: &mut TestAppContext) {
    let (window, view, changes) = open(cx, 900.).await;
    cx.update_window(window, |_, window, cx| {
        window.press(&key("4"), cx);
        assert_eq!(window.find("save-account").disabled(), Some(true));

        window.click("email", cx);
        window.press(&key("a"), cx);
        window.input("not an email", cx);
        window.render_frame(cx);
        assert_eq!(window.find("save-account").disabled(), Some(true));
        window.press("enter", cx);
        assert_eq!(view.read(cx).settings().email.as_ref(), "sam@example.com");

        window.press(&key("a"), cx);
        window.input("new@example.com", cx);
        window.render_frame(cx);
        window.click("save-account", cx);
        assert_eq!(view.read(cx).settings().email.as_ref(), "new@example.com");
        assert_eq!(window.find("save-account").disabled(), Some(true));
    })
    .unwrap();
    assert_eq!(changes.borrow().len(), 1);
}

#[gpui_kit::test]
async fn controls_stay_inside_a_narrow_window(cx: &mut TestAppContext) {
    let (window, _, _) = open(cx, 480.).await;
    cx.update_window(window, |_, window, cx| {
        for (shortcut, id) in [
            (&key("1"), "language"),
            (&key("3"), "weekly-summary"),
            (&key("4"), "email"),
            (&key("4"), "save-account"),
        ] {
            window.press(shortcut, cx);
            let bounds = window.find(id).bounds();
            assert!(
                bounds.left() >= px(0.) && bounds.right() <= px(480.),
                "{id}: {bounds:?}"
            );
        }
    })
    .unwrap();
}

fn click_position(
    window: &mut gpui_kit::Window,
    position: gpui_kit::Point<gpui_kit::Pixels>,
    cx: &mut gpui_kit::App,
) {
    // A drag of zero length is a native press and release at one point.
    window.drag(position, position, cx);
}
