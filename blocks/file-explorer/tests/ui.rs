use std::{cell::RefCell, rc::Rc};

use file_explorer::{ExplorerEvent, FileExplorer, ViewMode, sample_files};
use gpui_kit::component::{TitleBar, WindowExt as _};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, TestAppContext, Window, WindowBounds,
    WindowOptions, px, size,
};

/// The shortcut for `key` with Cmd on macOS and Ctrl elsewhere.
fn key(key: &str) -> String {
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    format!("{modifier}-{key}")
}

fn back_key() -> &'static str {
    if cfg!(target_os = "macos") {
        "cmd-["
    } else {
        "alt-left"
    }
}

fn forward_key() -> &'static str {
    if cfg!(target_os = "macos") {
        "cmd-]"
    } else {
        "alt-right"
    }
}

fn delete_key() -> &'static str {
    if cfg!(target_os = "macos") {
        "cmd-backspace"
    } else {
        "delete"
    }
}

type Events = Rc<RefCell<Vec<ExplorerEvent>>>;

struct Harness {
    window: AnyWindowHandle,
    view: Entity<FileExplorer>,
    events: Events,
}

impl Harness {
    async fn open(cx: &mut TestAppContext) -> Self {
        let events = Events::default();
        let sink = events.clone();
        let (window, view) = cx
            .update(|cx| {
                gpui_kit::init(cx);
                file_explorer::init(cx);
                let bounds = Bounds::new(Default::default(), size(px(900.), px(640.)));
                let options = WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..TitleBar::window_options()
                };
                gpui_kit::open_window(options, cx, move |window, cx| {
                    let view = cx.new(|cx| {
                        FileExplorer::new(sample_files(), &["Home", "Documents"], window, cx)
                    });
                    cx.subscribe(&view, move |_, event: &ExplorerEvent, _| {
                        sink.borrow_mut().push(event.clone());
                    })
                    .detach();
                    view
                })
            })
            .await
            .expect("open window");
        let harness = Self {
            window,
            view,
            events,
        };
        harness.step(cx, |_, _| {});
        harness
    }

    /// Run `f`, then draw and let deferred work finish, as a real window would.
    fn step(&self, cx: &mut TestAppContext, f: impl FnOnce(&mut Window, &mut App)) {
        cx.update_window(self.window, |_, window, cx| {
            f(window, cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(self.window, |_, window, cx| window.render_frame(cx))
            .unwrap();
    }

    fn press(&self, cx: &mut TestAppContext, keys: &str) {
        self.step(cx, |window, cx| window.press(keys, cx));
    }

    fn input(&self, cx: &mut TestAppContext, text: &str) {
        self.step(cx, |window, cx| window.input(text, cx));
    }

    fn click(&self, cx: &mut TestAppContext, id: &'static str) {
        self.step(cx, |window, cx| window.click(id, cx));
    }

    fn path(&self, cx: &mut TestAppContext) -> String {
        cx.read(|cx| self.view.read(cx).path())
    }

    fn selected(&self, cx: &mut TestAppContext) -> Vec<String> {
        cx.read(|cx| {
            let view = self.view.read(cx);
            view.selected().iter().map(|s| s.to_string()).collect()
        })
    }

    fn names(&self, cx: &mut TestAppContext) -> Vec<String> {
        cx.read(|cx| {
            let view = self.view.read(cx);
            view.visible_names(cx)
                .iter()
                .map(|s| s.to_string())
                .collect()
        })
    }

    fn dialog_open(&self, cx: &mut TestAppContext) -> bool {
        cx.update_window(self.window, |_, window, cx| window.has_active_dialog(cx))
            .unwrap()
    }

    fn events(&self) -> Vec<ExplorerEvent> {
        self.events.borrow().clone()
    }
}

#[gpui_kit::test]
async fn keyboard_navigation_and_history(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    assert_eq!(app.selected(cx), ["Projects"], "folders come first");

    app.press(cx, "enter");
    assert_eq!(app.path(cx), "Home/Documents/Projects");
    app.press(cx, back_key());
    assert_eq!(app.path(cx), "Home/Documents");
    app.press(cx, forward_key());
    assert_eq!(app.path(cx), "Home/Documents/Projects");
    app.press(cx, "backspace");
    assert_eq!(app.path(cx), "Home/Documents");
    assert_eq!(
        app.events(),
        [
            ExplorerEvent::Navigate("Home/Documents/Projects".into()),
            ExplorerEvent::Navigate("Home/Documents".into()),
            ExplorerEvent::Navigate("Home/Documents/Projects".into()),
            ExplorerEvent::Navigate("Home/Documents".into()),
        ]
    );
}

#[gpui_kit::test]
async fn typing_a_letter_selects_and_enter_opens_a_file(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.press(cx, "m");
    assert_eq!(app.selected(cx), ["Meeting notes.md"]);
    app.press(cx, "down");
    assert_eq!(app.selected(cx), ["Resume.pdf"]);
    app.press(cx, "enter");
    assert_eq!(
        app.events(),
        [ExplorerEvent::OpenFile("Home/Documents/Resume.pdf".into())]
    );
}

#[gpui_kit::test]
async fn f2_renames_and_keeps_the_extension(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.press(cx, "b");
    app.press(cx, "f2");
    assert!(cx.read(|cx| app.view.read(cx).is_renaming()));
    // The name is selected without ".csv", so typing replaces only the name.
    app.input(cx, "Plan");
    app.press(cx, "enter");
    assert!(!cx.read(|cx| app.view.read(cx).is_renaming()));
    assert_eq!(app.selected(cx), ["Plan.csv"]);
    assert!(app.names(cx).contains(&"Plan.csv".to_string()));
    assert_eq!(
        app.events(),
        [ExplorerEvent::Rename {
            from: "Home/Documents/Budget.csv".into(),
            to: "Home/Documents/Plan.csv".into(),
        }]
    );
    // The list has focus again, so the keyboard keeps working.
    app.press(cx, "up");
    assert_eq!(app.selected(cx), ["Meeting notes.md"]);
}

#[gpui_kit::test]
async fn escape_cancels_a_rename(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.press(cx, "b");
    app.press(cx, "f2");
    app.input(cx, "Other");
    app.press(cx, "escape");
    assert!(!cx.read(|cx| app.view.read(cx).is_renaming()));
    assert!(app.names(cx).contains(&"Budget.csv".to_string()));
    assert!(app.events().is_empty());
}

#[gpui_kit::test]
async fn delete_asks_before_removing(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.press(cx, "r");
    app.press(cx, delete_key());
    assert!(app.dialog_open(cx), "Delete asks first");
    assert!(app.names(cx).contains(&"Resume.pdf".to_string()));

    app.press(cx, "escape");
    assert!(!app.dialog_open(cx));
    assert!(app.names(cx).contains(&"Resume.pdf".to_string()));

    app.press(cx, delete_key());
    app.click(cx, "ok");
    assert!(!app.dialog_open(cx));
    assert!(!app.names(cx).contains(&"Resume.pdf".to_string()));
    assert_eq!(
        app.events(),
        [ExplorerEvent::Delete(vec![
            "Home/Documents/Resume.pdf".into()
        ])]
    );
}

#[gpui_kit::test]
async fn new_folder_starts_a_rename(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.press(cx, &key("shift-n"));
    assert!(cx.read(|cx| app.view.read(cx).is_renaming()));
    app.input(cx, "Drafts");
    app.press(cx, "enter");
    assert_eq!(app.selected(cx), ["Drafts"]);
    assert_eq!(
        app.events(),
        [
            ExplorerEvent::CreateFolder("Home/Documents/New folder".into()),
            ExplorerEvent::Rename {
                from: "Home/Documents/New folder".into(),
                to: "Home/Documents/Drafts".into(),
            },
        ]
    );
}

#[gpui_kit::test]
async fn search_filters_and_escape_returns_to_the_list(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.press(cx, &key("f"));
    app.input(cx, "budg");
    assert_eq!(app.names(cx), ["Budget.csv"]);
    assert_eq!(app.selected(cx), ["Budget.csv"]);

    app.press(cx, "escape");
    assert_eq!(app.names(cx).len(), 4, "the first Escape clears the search");
    app.press(cx, "escape");
    app.press(cx, "down");
    assert_eq!(
        app.selected(cx),
        ["Budget.csv"],
        "the second returns to the list"
    );
}

#[gpui_kit::test]
async fn sorting_and_multiple_selection(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.click(cx, "Size");
    assert_eq!(
        app.names(cx),
        ["Projects", "Meeting notes.md", "Budget.csv", "Resume.pdf"]
    );
    app.click(cx, "Size");
    assert_eq!(
        app.names(cx),
        ["Projects", "Resume.pdf", "Budget.csv", "Meeting notes.md"],
        "a second click reverses the order; folders stay first"
    );

    app.press(cx, "shift-down");
    assert_eq!(app.selected(cx).len(), 2);
    app.press(cx, &key("a"));
    assert_eq!(app.selected(cx).len(), 4);
    app.press(cx, &key("shift-c"));
    let Some(ExplorerEvent::CopyPath(paths)) = app.events().pop() else {
        panic!("expected CopyPath");
    };
    assert_eq!(paths.len(), 4);
}

#[gpui_kit::test]
async fn grid_view_moves_with_left_and_right(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.press(cx, &key("2"));
    assert_eq!(cx.read(|cx| app.view.read(cx).view_mode()), ViewMode::Grid);
    app.press(cx, "right");
    assert_eq!(app.selected(cx), ["Budget.csv"]);
    app.press(cx, "left");
    assert_eq!(app.selected(cx), ["Projects"]);
    app.press(cx, &key("1"));
    assert_eq!(cx.read(|cx| app.view.read(cx).view_mode()), ViewMode::List);
}

#[gpui_kit::test]
async fn typing_a_path_in_the_address_bar(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    let editing = |cx: &mut TestAppContext| cx.read(|cx| app.view.read(cx).is_editing_address());

    // The whole path is selected, so typing replaces it. Case and \ don't matter.
    app.press(cx, &key("l"));
    assert!(editing(cx));
    app.input(cx, "home\\pictures\\HOLIDAY");
    app.press(cx, "enter");
    assert!(!editing(cx));
    assert_eq!(app.path(cx), "Home/Pictures/Holiday");

    // A path relative to the open folder, ending in a file, opens the file.
    app.press(cx, &key("l"));
    app.input(cx, "beach.jpg");
    app.press(cx, "enter");
    assert_eq!(app.selected(cx), ["beach.jpg"]);
    assert_eq!(
        app.events().pop(),
        Some(ExplorerEvent::OpenFile(
            "Home/Pictures/Holiday/beach.jpg".into()
        ))
    );

    // A path that doesn't exist keeps the box open; Escape puts the breadcrumb back.
    app.press(cx, &key("l"));
    app.input(cx, "Home/Nope");
    app.press(cx, "enter");
    assert!(editing(cx));
    assert_eq!(app.path(cx), "Home/Pictures/Holiday");
    app.press(cx, "escape");
    assert!(!editing(cx));
    app.press(cx, "down");
    assert_eq!(app.selected(cx), ["hills.jpg"], "the list has focus again");

    app.click(cx, "copy-folder-path");
    assert_eq!(
        app.events().pop(),
        Some(ExplorerEvent::CopyPath(vec![
            "Home/Pictures/Holiday".into()
        ]))
    );
}

#[gpui_kit::test]
async fn toolbar_buttons_navigate(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.click(cx, "up");
    assert_eq!(app.path(cx), "Home");
    app.click(cx, "back");
    assert_eq!(app.path(cx), "Home/Documents");
    app.click(cx, "forward");
    assert_eq!(app.path(cx), "Home");
}
