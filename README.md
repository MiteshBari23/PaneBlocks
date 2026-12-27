# PaneBlocks (working name)

Copy-paste blocks for Rust desktop apps built with [GPUI Kit](https://gpui-kit.com).
A block is a complete section of an app, such as a settings window or a file
explorer, in one Rust file you copy and own. Blocks show sample data; you
connect your own logic.

## Layout

| Path | What |
| --- | --- |
| `blocks/<name>/` | One block. `src/<name>.rs` is the file users copy; `src/main.rs` runs it; `tests/` drives it. |
| `previews/<name>-web/` | The same block compiled to WebAssembly for the website's live preview. |
| `scripts/build-web.sh` | Builds a preview into `previews/<name>-web/www/pkg`. |
| `scripts/serve.mjs` | Serves a preview folder locally: `node scripts/serve.mjs previews/settings-window-web/www`. |
| `site/` | The gallery website (Astro). `cd site && npm install && npm run dev`. Build the previews first. |

GPUI Kit is pinned to `=1.1.0` in the root `Cargo.toml`: GPUI is pre-1.0, so
upgrade on purpose and rerun every block's tests.

## Blocks

| Block | Desktop | Browser preview |
| --- | --- | --- |
| [Settings window](blocks/settings-window) | Works, 9 tests pass | Works (WebGPU, falls back to WebGL2) |
| [Command palette](blocks/command-palette) | Works, 6 tests pass | Works (WebGPU, falls back to WebGL2) |
| [File explorer](blocks/file-explorer) | Works, 10 tests pass | Works (WebGPU, falls back to WebGL2) |

## Requirements

- Rust 1.100 or later, and `rustup target add wasm32-unknown-unknown` for previews.
- Windows: GPUI Kit recommends the MSVC toolchain (Visual Studio Build Tools
  with "Desktop development with C++"). The GNU toolchain with MinGW-w64 also works.
- Previews: `wasm-bindgen-cli` at the same version as `wasm-bindgen` in `Cargo.lock` (0.2.131).
- Website: Node 22.23 or later (Astro 7).
