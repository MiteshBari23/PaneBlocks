# PaneBlocks

Copy-paste blocks for Rust desktop apps built with [GPUI Kit](https://gpui-kit.com).
A block is a complete section of an app, such as a settings window or a file
explorer, in one Rust file you copy and own. Blocks show sample data; you
connect your own logic.

**[Browse the blocks and try them live in your browser](https://miteshbari23.github.io/PaneBlocks/)**

## Use a block

1. Add GPUI Kit to your app: `gpui-kit = "=1.1.0"`, the version every block is tested with.
2. Copy the block file, for example [`blocks/file-explorer/src/file_explorer.rs`](blocks/file-explorer/src/file_explorer.rs), into your project.
3. Replace the sample data and handle the events it emits. Each block's README says where.

To try one first, clone this repo and run `cargo run -p file-explorer`.

## Blocks

| Block | What it is |
| --- | --- |
| [Settings window](blocks/settings-window) | Custom title bar, collapsible sidebar and four settings pages. |
| [Command palette](blocks/command-palette) | Ctrl+K search over files and commands, with shortcut hints. |
| [File explorer](blocks/file-explorer) | Folder tree, list and grid views, search, sorting, rename and an editable address bar. |
| [Floating island](blocks/floating-island) | A pill at the top of the screen for timers, music, downloads and calls. |
| [AI chat](blocks/ai-chat) | Streaming Markdown replies, code with Copy, stop, retry and edit, and past chats on the left. |
| [Notification centre](blocks/notification-centre) | A bell with an unread badge and a panel of notifications: read, snooze, dismiss, actions and Do Not Disturb. |

Every block supports light and dark themes and works fully from the keyboard,
on Windows, macOS and Linux. Missing a block you need? [Open an issue](https://github.com/MiteshBari23/PaneBlocks/issues).

## Working on this repo

| Path | What |
| --- | --- |
| `blocks/<name>/` | One block. `src/<name>.rs` is the file users copy; `src/main.rs` runs it; `tests/` drives it. |
| `previews/<name>-web/` | The same block compiled to WebAssembly for the website's live preview. |
| `scripts/build-web.sh` | Builds a preview into `previews/<name>-web/www/pkg`. |
| `scripts/serve.mjs` | Serves a preview folder locally: `node scripts/serve.mjs previews/settings-window-web/www`. |
| `site/` | The gallery website (Astro). `cd site && npm install && npm run dev`. Build the previews first. |

GPUI Kit is pinned to `=1.1.0` in the root `Cargo.toml`: GPUI is pre-1.0, so
upgrade on purpose and rerun every block's tests.

### Requirements

- Rust 1.100 or later, and `rustup target add wasm32-unknown-unknown` for previews.
- Windows: GPUI Kit recommends the MSVC toolchain (Visual Studio Build Tools
  with "Desktop development with C++"). The GNU toolchain with MinGW-w64 also works.
- Previews: `wasm-bindgen-cli` at the same version as `wasm-bindgen` in `Cargo.lock` (0.2.131).
- Website: Node 22.23 or later (Astro 7).

## Licence

[MIT](LICENSE). Icons are from [Lucide](https://lucide.dev/) (ISC), shipped with GPUI Kit.
Not affiliated with GPUI Kit or Zed.
