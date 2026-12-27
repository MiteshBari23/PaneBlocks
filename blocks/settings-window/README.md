# Settings window

A complete settings window for a GPUI Kit desktop app: custom title bar,
collapsible sidebar, and four pages (General, Appearance, Notifications,
Account). Light and dark themes, keyboard shortcuts, and a layout that still
works at 480 px wide.

The whole block is one file: [`src/settings_window.rs`](src/settings_window.rs).
It uses sample data and does no I/O. You connect your own storage.

## Use it in your app

1. Add GPUI Kit: `gpui-kit = "=1.1.0"` (the version this block is tested with).
2. Copy `src/settings_window.rs` into your project.
3. Open it (see [`src/main.rs`](src/main.rs) for the full example):

```rust
gpui_kit::init(cx);
settings_window::init(cx); // binds the shortcuts

let options = WindowOptions { ..TitleBar::window_options() };
gpui_kit::open_window(options, cx, |window, cx| {
    let view = cx.new(|cx| SettingsWindow::new(load_settings(), window, cx));
    cx.subscribe(&view, |_, SettingsEvent::Changed(settings), _| save(settings)).detach();
    view
})
.detach_and_log_err(cx);
```

4. Replace `AppSettings` and the pages with your own settings.

## What it does for you

| | |
| --- | --- |
| Theme | System / Light / Dark. System follows the OS while the window is open. |
| Text size | Small / Medium / Large. Text, controls and spacing scale together. |
| Account form | Save is enabled only when something changed and the input is valid. Enter also saves. |
| Dependent settings | "Play a sound" and "Weekly summary" are disabled while notifications are off. |
| Narrow windows | Below 680 px the sidebar shows icons only, and controls wrap under their labels. |

## Keyboard

| Shortcut (Ctrl on Windows/Linux, Cmd on macOS) | Action |
| --- | --- |
| Ctrl+1 … Ctrl+4 | Go to General, Appearance, Notifications, Account |
| Ctrl+B | Collapse or expand the sidebar |
| Tab / Shift+Tab | Move between controls |
| Space | Toggle the focused switch |
| ↑ ↓ in the sidebar | Move between pages |

## Run and test

```sh
cargo run -p settings-window
cargo test -p settings-window
```

The tests open the real window headlessly and use the mouse and keyboard:
shortcuts (also while typing in a field), Tab-and-Space on a switch, disabled
settings, theme and text size, account validation, and the 480 px layout.
