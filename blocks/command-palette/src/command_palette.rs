//! Command palette: an app window where every file and command is one search away.
//!
//! Copy this file into your project, then:
//!
//! 1. Call [`init`] once, after `gpui_kit::init(cx)`, to bind the shortcuts.
//! 2. Open a window with `TitleBar::window_options()` and [`CommandPaletteApp::new`].
//! 3. Replace the sample [`FILES`] and the list in `CommandPaletteApp::groups`
//!    with your own commands, and subscribe to [`AppCommand`] to run them.
//!
//! The block does no I/O. It switches the theme itself and reports every
//! command as an event.

use std::{cell::Cell, rc::Rc};

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, IndexPath, Sizable as _, Theme, ThemeMode,
    TitleBar, WindowExt as _,
    button::{Button, ButtonVariants as _},
    command::{Command, CommandGroup, CommandItem, CommandState},
    h_flex,
    kbd::Kbd,
    notification::Notification,
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    InteractiveElement as _, IntoElement, KeyBinding, MouseButton, ParentElement as _, Render,
    SharedString, Styled as _, Window, actions, div, px,
};

actions!(command_palette, [OpenPalette, NewFile, SaveFile, CloseFile]);

/// Cmd on macOS, Ctrl elsewhere.
macro_rules! shortcut {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $key)
        } else {
            concat!("ctrl-", $key)
        }
    };
}

/// Bind the block's keyboard shortcuts.
///
/// They have no key context, so the palette can show them next to its items
/// (it is drawn in a dialog, outside the app view).
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(shortcut!("k"), OpenPalette, None),
        KeyBinding::new(shortcut!("n"), NewFile, None),
        KeyBinding::new(shortcut!("s"), SaveFile, None),
        KeyBinding::new(shortcut!("w"), CloseFile, None),
    ]);
}

// ---------------------------------------------------------------------------
// Data: replace with your own files and commands.
// ---------------------------------------------------------------------------

/// Sample recent files: name and folder. The folder is searchable too.
pub const FILES: [(&str, &str); 5] = [
    ("Roadmap.md", "Plans"),
    ("Meeting notes.md", "Team"),
    ("Ideas.md", "Personal"),
    ("Budget.csv", "Finance"),
    ("Reading list.md", "Personal"),
];

/// Every command the app can run, from the palette or a shortcut.
#[derive(Clone, Debug, PartialEq)]
pub enum AppCommand {
    NewFile,
    OpenFile(SharedString),
    SaveFile(SharedString),
    CloseFile,
    SetTheme(ThemeMode),
}

// ---------------------------------------------------------------------------
// View
// ---------------------------------------------------------------------------

pub struct CommandPaletteApp {
    open_file: Option<SharedString>,
    palette: Entity<CommandState>,
    palette_open: bool,
    focus_handle: FocusHandle,
}

impl EventEmitter<AppCommand> for CommandPaletteApp {}

impl Focusable for CommandPaletteApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl CommandPaletteApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        Self {
            open_file: None,
            palette: cx.new(|cx| CommandState::new(window, cx)),
            palette_open: false,
            focus_handle,
        }
    }

    pub fn open_file(&self) -> Option<&SharedString> {
        self.open_file.as_ref()
    }

    pub fn is_palette_open(&self) -> bool {
        self.palette_open
    }

    /// Every command goes through here, so there is one place that runs them.
    pub fn run(&mut self, command: AppCommand, window: &mut Window, cx: &mut Context<Self>) {
        match &command {
            AppCommand::NewFile => self.open_file = Some("Untitled".into()),
            AppCommand::OpenFile(name) => self.open_file = Some(name.clone()),
            AppCommand::SaveFile(name) => {
                window.push_notification(Notification::new().message(format!("Saved {name}")), cx);
            }
            AppCommand::CloseFile => self.open_file = None,
            AppCommand::SetTheme(mode) => Theme::change(*mode, Some(window), cx),
        }
        cx.emit(command);
        cx.notify();
    }

    /// The palette's contents, grouped. Each item is paired with the command it runs.
    fn groups(&self, cx: &App) -> Vec<(&'static str, Vec<(AppCommand, CommandItem)>)> {
        let open = self.open_file.clone();
        let dark = cx.theme().is_dark();
        vec![
            (
                "File",
                vec![
                    (
                        AppCommand::NewFile,
                        CommandItem::new()
                            .label("New file")
                            .icon(IconName::Plus)
                            .action(Box::new(NewFile)),
                    ),
                    (
                        AppCommand::SaveFile(open.clone().unwrap_or_default()),
                        CommandItem::new()
                            .label("Save")
                            .icon(IconName::Check)
                            .action(Box::new(SaveFile))
                            .disabled(open.is_none()),
                    ),
                    (
                        AppCommand::CloseFile,
                        CommandItem::new()
                            .label("Close file")
                            .icon(IconName::Close)
                            .action(Box::new(CloseFile))
                            .disabled(open.is_none()),
                    ),
                ],
            ),
            (
                "Recent files",
                FILES
                    .iter()
                    .map(|(name, folder)| {
                        (
                            AppCommand::OpenFile((*name).into()),
                            CommandItem::new()
                                .label(*name)
                                .icon(IconName::FileText)
                                .keywords([*folder]),
                        )
                    })
                    .collect(),
            ),
            (
                "Theme",
                vec![
                    (
                        AppCommand::SetTheme(ThemeMode::Light),
                        CommandItem::new()
                            .label("Light theme")
                            .icon(IconName::Sun)
                            .checked(!dark),
                    ),
                    (
                        AppCommand::SetTheme(ThemeMode::Dark),
                        CommandItem::new()
                            .label("Dark theme")
                            .icon(IconName::Moon)
                            .checked(dark),
                    ),
                ],
            ),
        ]
    }

    pub fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette_open {
            self.palette
                .update(cx, |palette, cx| palette.focus(window, cx));
            return;
        }
        self.palette_open = true;
        self.palette
            .update(cx, |palette, cx| palette.set_query("", window, cx));

        let palette = self.palette.clone();
        let this = cx.weak_entity();
        let focus_on_mount = Rc::new(Cell::new(true));
        window.open_dialog(cx, move |dialog, _, _| {
            let palette = palette.clone();
            let this = this.clone();
            let close_owner = this.clone();
            let focus_on_mount = focus_on_mount.clone();
            dialog
                .close_button(false)
                .p_0()
                .on_close(move |_, _, cx| {
                    _ = close_owner.update(cx, |app, _| app.palette_open = false);
                })
                .content(move |content, window, cx| {
                    if focus_on_mount.replace(false) {
                        let palette = palette.clone();
                        window.defer(cx, move |window, cx| {
                            palette.update(cx, |palette, cx| palette.focus(window, cx));
                        });
                    }
                    let Some(app) = this.upgrade() else {
                        return content;
                    };
                    let confirm_owner = this.clone();
                    let mut command = Command::new(&palette)
                        .large()
                        .bordered(false)
                        .rounded(cx.theme().radius_lg)
                        .max_h(px(480.))
                        .placeholder("Search files and commands...")
                        .on_confirm(move |index, window, cx| {
                            window.close_dialog(cx);
                            _ = confirm_owner.update(cx, |app, cx| app.confirm(index, window, cx));
                        });
                    for (heading, items) in app.read(cx).groups(cx) {
                        command = command.group(
                            CommandGroup::new()
                                .label(heading)
                                .items(items.into_iter().map(|(_, item)| item)),
                        );
                    }
                    content.child(command)
                })
        });
    }

    /// Run the command behind a picked palette item.
    ///
    /// The palette also dispatches the item's action, but from inside its
    /// dialog, where this view's action handlers don't hear it. So picks are
    /// run here, and the actions only provide the shortcut hints.
    fn confirm(&mut self, index: IndexPath, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = false;
        let command = self
            .groups(cx)
            .into_iter()
            .nth(index.section)
            .and_then(|(_, items)| items.into_iter().nth(index.row))
            .map(|(command, _)| command);
        if let Some(command) = command {
            self.run(command, window, cx);
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(name) = self.open_file.clone() {
            self.run(AppCommand::SaveFile(name), window, cx);
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open_file.is_some() {
            self.run(AppCommand::CloseFile, window, cx);
        }
    }

    // -- Rendering ----------------------------------------------------------

    fn render_title_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        TitleBar::new().child(
            h_flex()
                .w_full()
                .pr_2()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child("Notes"),
                )
                .child(
                    // Stop the title bar from starting a window drag here.
                    h_flex()
                        .gap_1()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            Button::new("search")
                                .ghost()
                                .small()
                                .icon(IconName::Search)
                                .label("Search")
                                .tooltip("Search files and commands")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_palette(window, cx);
                                })),
                        )
                        .children(palette_hint(window)),
                )
                // Same width as the title, so the search stays centered.
                .child(div().flex_1()),
        )
    }

    fn render_body(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        match &self.open_file {
            Some(name) => {
                let folder = FILES
                    .iter()
                    .find(|(file, _)| *file == name.as_ref())
                    .map_or("Unsaved", |(_, folder)| folder);
                v_flex()
                    .w_full()
                    .max_w(px(720.))
                    .gap_2()
                    .child(div().text_sm().text_color(muted).child(folder))
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name.clone()),
                    )
                    .child(
                        div()
                            .pt_4()
                            .text_color(muted)
                            .child("Sample text. Your editor goes here."),
                    )
                    .into_any_element()
            }
            None => v_flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("No file open"),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .text_color(muted)
                        .child("Search files and commands with")
                        .children(palette_hint(window)),
                )
                .child(
                    Button::new("open-palette")
                        .outline()
                        .label("Open command palette")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_palette(window, cx);
                        })),
                )
                .into_any_element(),
        }
    }
}

/// The palette shortcut, as the user has it bound.
fn palette_hint(window: &Window) -> Option<Kbd> {
    Kbd::binding_for_action(&OpenPalette, None, window)
}

impl Render for CommandPaletteApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .id("command-palette-app")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &OpenPalette, window, cx| {
                this.open_palette(window, cx);
            }))
            .on_action(cx.listener(|this, _: &NewFile, window, cx| {
                this.run(AppCommand::NewFile, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SaveFile, window, cx| this.save(window, cx)))
            .on_action(cx.listener(|this, _: &CloseFile, window, cx| this.close(window, cx)))
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_title_bar(window, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .p_8()
                    .items_center()
                    .justify_center()
                    .child(self.render_body(window, cx)),
            )
    }
}
