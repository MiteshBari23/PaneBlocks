# Command palette

A small notes app built around a command palette: press Ctrl+K, type, and
press Enter to open a file, run a command or switch the theme. Every command
also has its own shortcut, and the palette shows those shortcuts next to each
item.

The whole block is one file: [`src/command_palette.rs`](src/command_palette.rs).
It uses sample files and does no I/O. You connect your own commands.

## Use it in your app

1. Add GPUI Kit: `gpui-kit = "=1.1.0"` (the version this block is tested with).
2. Copy `src/command_palette.rs` into your project.
3. Open it (see [`src/main.rs`](src/main.rs) for the full example):

```rust
gpui_kit::init(cx);
command_palette::init(cx); // binds the shortcuts

let options = WindowOptions { ..TitleBar::window_options() };
gpui_kit::open_window(options, cx, |window, cx| {
    let view = cx.new(|cx| CommandPaletteApp::new(window, cx));
    cx.subscribe(&view, |_, command: &AppCommand, _| run(command)).detach();
    view
})
.detach_and_log_err(cx);
```

4. Replace `FILES` and the list in `CommandPaletteApp::groups` with your own
   commands. Add a variant to `AppCommand` for each one.

## What it does for you

| | |
| --- | --- |
| Search | Matches names and extra keywords: "finance" finds `Budget.csv` by its folder. |
| Groups | File, Recent files and Theme, with headings that hide when nothing in them matches. |
| Disabled commands | Save and Close file are disabled while no file is open. |
| Current state | The active theme has a check mark. |
| One code path | Palette picks and shortcuts both go through `run`, which emits an `AppCommand`. |

The palette itself is GPUI Kit's `Command` component in a `Dialog`. The block
adds the window, the commands and the wiring.

## Keyboard

| Shortcut (Ctrl on Windows/Linux, Cmd on macOS) | Action |
| --- | --- |
| Ctrl+K | Open the command palette |
| ↑ ↓, Enter | Move through results, run the highlighted one |
| Escape | Clear the search, then close the palette |
| Ctrl+N | New file |
| Ctrl+S | Save |
| Ctrl+W | Close file |

The shortcuts are bound without a key context, so they work wherever focus
is in the window and the palette, which is drawn in a dialog outside the app
view, can show them. Change the keys in `init` if your app already uses them.

## Run and test

```sh
cargo run -p command-palette
cargo test -p command-palette
```

The tests open the real window headlessly and use the keyboard and mouse:
search and Enter, Escape behavior, disabled commands, theme switching, the
open buttons, and that shortcuts still work after the palette closes.
