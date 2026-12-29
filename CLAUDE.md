# PaneBlocks

"shadcn blocks" for Rust desktop apps: finished, working sections of a desktop
app that developers copy into their own project and then own. Built on GPUI Kit.
PaneBlocks is a working name.

- **Component**: a small part (button, input, table). GPUI Kit provides these;
  don't rebuild them.
- **Block**: a complete section made from components (settings window, file
  explorer). This is what we make.

## Layout

- `blocks/<name>/`: one crate per block, picked up by the `blocks/*` workspace glob.
  `src/<name>.rs` is the file people copy; `src/main.rs` runs it; `tests/` drives it.
- `previews/<name>-web/`: the block compiled to WebAssembly for the gallery.
  Build with `scripts/build-web.sh <name>-web`, serve with `node scripts/serve.mjs previews/<name>-web/www`.
- `site/`: the gallery website (Astro, static). It reads each block's source and README at
  build time and copies built previews from `previews/*/www`. Screenshots live in `site/public/shots`.
- `Cargo.toml`: shared package settings and dependency versions.

## Commands

Run from the repo root:

```sh
cargo run -p settings-window       # or -p command-palette, -p file-explorer, -p floating-island
cargo test -p settings-window
cargo clippy --workspace --all-targets
cargo fmt --all
bash scripts/build-web.sh command-palette-web   # browser preview, before building the site
cd site && npm run dev               # or npm run build
```

## Block rules

- People copy the source, so keep each block in one Rust file where possible,
  readable without the rest of this repo, and free of shared internal crates.
- UI only. Use sample data and make it obvious where developers connect their own.
- Support light and dark themes, using theme colors instead of hardcoded ones.
- Every action must work from the keyboard.
- Use original icons and designs, never Microsoft's assets.
- Keep blocks cross-platform (Windows, macOS, Linux). Browser previews through
  WebAssembly are planned, so keep OS-specific calls out of the UI code.

## Dependencies

- `gpui-kit` is pinned to an exact version because updates can break blocks.
  Upgrade only on purpose, then rebuild and check every block.
- Inherit shared versions with `workspace = true`.
- GPUI changes quickly. Check the docs (https://gpui-kit.com/) or the source of
  the pinned version before using an API; don't rely on memory.

## Roadmap

1. Settings window: title bar, sidebar and settings page. Done, with a working WASM preview.
2. File explorer and command palette (done, with WASM previews), taskbar/launcher.
3. Gallery website with live WebAssembly previews, code and a copy button.
   Built in `site/` (not deployed yet).
   Launch with three polished blocks to test demand.
4. Later: a CLI (`paneblocks add file-explorer`) and paid advanced blocks or app
   templates. Basic blocks stay free and open source.

Don't start later steps unless asked.
