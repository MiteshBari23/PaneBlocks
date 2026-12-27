# File explorer

A file explorer for a GPUI Kit desktop app: a folder tree, a file list with
list and grid views, search, sorting, rename, delete and a context menu. It
works fully from the keyboard and in light and dark themes.

The whole block is one file: [`src/file_explorer.rs`](src/file_explorer.rs).
It uses sample files and does no I/O. It updates its own copy of the files so
the UI responds at once, and reports each change as an event for your code to
carry out.

## Use it in your app

1. Add GPUI Kit: `gpui-kit = "=1.1.0"` (the version this block is tested with).
2. Copy `src/file_explorer.rs` into your project.
3. Open it (see [`src/main.rs`](src/main.rs) for the full example):

```rust
gpui_kit::init(cx);
file_explorer::init(cx); // binds the shortcuts

let options = WindowOptions { ..TitleBar::window_options() };
gpui_kit::open_window(options, cx, |window, cx| {
    let view = cx.new(|cx| FileExplorer::new(my_files(), &["Home"], window, cx));
    cx.subscribe(&view, |_, event: &ExplorerEvent, _| handle(event)).detach();
    view
})
.detach_and_log_err(cx);
```

4. Build an `Entry` tree from your own files instead of `sample_files()`, and
   handle each `ExplorerEvent`:

| Event | When |
| --- | --- |
| `Navigate(path)` | A folder was opened. Load its contents here if you load lazily. |
| `OpenFile(path)` | A file was opened with Enter, a double-click or the menu. |
| `Rename { from, to }` | A rename was saved. Empty names and names already taken are refused. |
| `Delete(paths)` | The user confirmed a delete. Your app decides between trash and permanent delete. |
| `CreateFolder(path)` | A new folder was made (a `Rename` follows if the user names it). |
| `CopyPath(paths)` | The paths were copied to the clipboard. |

Paths are `/`-separated and start at the root folder, such as `Home/Documents/Budget.csv`.

## What it does for you

| | |
| --- | --- |
| Folder tree | GPUI Kit's `Tree`. Picking a folder opens it; the open folder stays highlighted and its parents expand. |
| History | Back, Forward and Up, plus a clickable path bar. |
| Address bar | Click its empty space (or Ctrl+L) to type a path: from the root (`Home/Pictures`) or the open folder (`Projects`), with / or \\, any case. A file path opens the file. A copy button copies the folder's path. |
| File list | Name, Modified, Size and Kind. Click a column to sort, again to reverse. Folders always come first. |
| Grid view | Tiles that wrap with the window width. The arrow keys move in two directions. |
| Selection | Click, Ctrl+click and Shift+click, Shift+↑ ↓, Ctrl+A, and typing a letter to jump. |
| Rename | In place. The name is selected without its extension. |
| Delete | Asks first, with Cancel focused, then shows a short notice. |
| Search | Filters the open folder as you type. |
| Context menu | Right-click or Shift+F10: Open, Rename, Copy path, Delete; on empty space, New folder and the other view. |
| Empty states | For an empty folder and for a search with no matches. |
| Status bar | Item count, and the selected file and its size. |

## Keyboard

| Shortcut (Ctrl on Windows/Linux, Cmd on macOS) | Action |
| --- | --- |
| ↑ ↓ (and ← → in grid view), Home, End | Move the selection |
| Shift+↑ ↓, Ctrl+A | Select several, select all |
| A letter | Jump to the next item starting with it |
| Enter | Open the folder or file |
| Alt+← / Alt+→ / Alt+↑ (macOS: Cmd+[ / Cmd+] / Cmd+↑), Backspace | Back / forward / up one folder |
| F2 | Rename (Enter saves, Escape cancels) |
| Delete (macOS: Cmd+Backspace) | Delete, after you confirm |
| Ctrl+Shift+N | New folder |
| Ctrl+F | Search this folder (Escape clears it, then returns to the list) |
| Ctrl+1 / Ctrl+2 | List / grid view |
| Ctrl+Shift+C | Copy the selected paths (the folder's path if nothing is selected) |
| Ctrl+L, Alt+D (macOS: Cmd+L) | Type a path in the address bar (Enter opens it, Escape cancels) |
| Shift+F10 | Context menu |
| Tab | Move between the toolbar, tree, search and file list |

The list keys only apply while the file list has focus, so typing in the
search box or the rename box is never taken over.

## Limits

- The list draws every item. That is fine for hundreds of files; for
  thousands, switch the rows to `uniform_list`.
- Shift+F10 opens the menu at the bottom-left of the list, not at the selected row.
- Drag and drop, copy and paste between folders, file previews and tabs are not included.

## Run and test

```sh
cargo run -p file-explorer
cargo test -p file-explorer
```

The tests open the real window headlessly and use the keyboard and mouse:
navigation and history, type-to-select, rename and cancel, delete with
confirmation, new folder, search, sorting, multiple selection, grid view and
the toolbar buttons.
