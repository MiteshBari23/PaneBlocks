use std::{cell::RefCell, rc::Rc};

use command_palette::{AppCommand, CommandPaletteApp};
use gpui_kit::component::{ActiveTheme as _, ThemeMode, TitleBar, WindowExt as _};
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

type Commands = Rc<RefCell<Vec<AppCommand>>>;

struct Harness {
    window: AnyWindowHandle,
    view: Entity<CommandPaletteApp>,
    commands: Commands,
}

impl Harness {
    async fn open(cx: &mut TestAppContext) -> Self {
        let commands = Commands::default();
        let sink = commands.clone();
        let (window, view) = cx
            .update(|cx| {
                gpui_kit::init(cx);
                command_palette::init(cx);
                let bounds = Bounds::new(Default::default(), size(px(900.), px(640.)));
                let options = WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..TitleBar::window_options()
                };
                gpui_kit::open_window(options, cx, move |window, cx| {
                    let view = cx.new(|cx| CommandPaletteApp::new(window, cx));
                    cx.subscribe(&view, move |_, command: &AppCommand, _| {
                        sink.borrow_mut().push(command.clone());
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
            commands,
        };
        harness.step(cx, |_, _| {});
        harness
    }

    /// Run `f`, then draw and let deferred work (such as the palette taking
    /// focus) finish, as the next frames of a real window would.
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

    /// Open the palette with the shortcut, type `query` and press Enter.
    fn pick(&self, cx: &mut TestAppContext, query: &str) {
        self.press(cx, &key("k"));
        self.input(cx, query);
        self.press(cx, "enter");
    }

    fn open_file(&self, cx: &mut TestAppContext) -> Option<String> {
        cx.read(|cx| self.view.read(cx).open_file().map(|f| f.to_string()))
    }

    fn palette_open(&self, cx: &mut TestAppContext) -> bool {
        let in_view = cx.read(|cx| self.view.read(cx).is_palette_open());
        let dialog = cx
            .update_window(self.window, |_, window, cx| window.has_active_dialog(cx))
            .unwrap();
        assert_eq!(in_view, dialog, "view and dialog disagree");
        in_view
    }

    fn commands(&self) -> Vec<AppCommand> {
        self.commands.borrow().clone()
    }
}

#[gpui_kit::test]
async fn search_and_enter_open_a_file(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    // The folder is searchable, not only the name.
    app.pick(cx, "finance");
    assert_eq!(app.open_file(cx).as_deref(), Some("Budget.csv"));
    assert!(!app.palette_open(cx));
    assert_eq!(app.commands(), [AppCommand::OpenFile("Budget.csv".into())]);
}

#[gpui_kit::test]
async fn shortcuts_work_after_the_palette_closes(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.pick(cx, "roadmap");
    app.press(cx, &key("w"));
    assert_eq!(app.open_file(cx), None);
    app.press(cx, &key("n"));
    assert_eq!(app.open_file(cx).as_deref(), Some("Untitled"));
}

#[gpui_kit::test]
async fn escape_clears_the_query_then_closes(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.press(cx, &key("k"));
    app.input(cx, "ideas");
    app.press(cx, "escape");
    assert!(
        app.palette_open(cx),
        "the first Escape only clears the query"
    );
    app.press(cx, "escape");
    assert!(!app.palette_open(cx));

    app.press(cx, &key("n"));
    assert_eq!(app.commands(), [AppCommand::NewFile]);
}

#[gpui_kit::test]
async fn save_needs_an_open_file(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.press(cx, &key("s"));
    app.pick(cx, "save"); // disabled, so Enter does nothing
    assert!(app.palette_open(cx));
    app.press(cx, "escape");
    app.press(cx, "escape");
    assert!(app.commands().is_empty());

    app.press(cx, &key("n"));
    app.press(cx, &key("s"));
    app.pick(cx, "save");
    let saved = AppCommand::SaveFile("Untitled".into());
    assert_eq!(app.commands(), [AppCommand::NewFile, saved.clone(), saved]);
}

#[gpui_kit::test]
async fn theme_commands_switch_the_theme(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.pick(cx, "dark theme");
    assert!(cx.read(|cx| cx.theme().is_dark()));
    app.pick(cx, "light theme");
    assert!(cx.read(|cx| !cx.theme().is_dark()));
    assert_eq!(
        app.commands(),
        [
            AppCommand::SetTheme(ThemeMode::Dark),
            AppCommand::SetTheme(ThemeMode::Light),
        ]
    );
}

#[gpui_kit::test]
async fn buttons_open_the_palette(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    for button in ["search", "open-palette"] {
        app.click(cx, button);
        assert!(app.palette_open(cx), "{button}");
        app.press(cx, "escape");
        assert!(!app.palette_open(cx), "{button}");
    }
}
