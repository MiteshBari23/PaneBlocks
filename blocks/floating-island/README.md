# Floating island

A small pill at the top of the screen, above every app, for live activity from
your app: a timer, music, a download, a call. Click it to open a card with
controls. Alerts such as an incoming call or a message open it by themselves.
When there's nothing to show, it shrinks away and disappears. It springs
between sizes, and works from the keyboard and in light and dark themes.

The block is one file: [`src/floating_island.rs`](src/floating_island.rs).
It shows what your app sends it and does no I/O. The window setup (transparent,
always on top, never taking focus) is in [`src/main.rs`](src/main.rs).

## Use it in your app

1. Add GPUI Kit: `gpui-kit = "=1.1.0"` (the version this block is tested with).
2. Copy `src/floating_island.rs` into your project. Its icons come from the full
   Lucide set, so start the app with `.with_assets(gpui_kit::assets::AllAssets)`.
3. Copy the window code from `src/main.rs`: `open_island_window`, `fit_window`,
   and on Windows `hwnd` and `remove_window_shadow`. On Windows they need the
   `raw-window-handle` and `windows` crates listed in [`Cargo.toml`](Cargo.toml).
4. Send it your activity, and handle its buttons:

```rust
island.update(cx, |island, cx| {
    island.show("tea", Activity::Timer { seconds_left: 300, running: true }, cx);
    island.alert("msg-1", Alert::Message { from: "Sam".into(), text: "Lunch?".into() }, cx);
});

cx.subscribe(&island, |_, event: &IslandEvent, _| match event {
    IslandEvent::Action { id, action } => handle(id, *action),
})
.detach();
```

| Method | What it does |
| --- | --- |
| `show(id, activity)` | Adds an activity, or updates the one with that id. Call it again whenever the value changes. |
| `remove(id)` | Ends an activity. With none left, the island disappears. |
| `alert(id, alert)` | A one-off event. It closes after a few seconds; an incoming call stays until answered, and other alerts are dropped while it rings. |
| `clear()` | Removes everything. |
| `window_height()` | The height the window needs, or `None` when it can be hidden. `main.rs` uses it. |

Activities: `Timer`, `Music`, `Download`, `Call`. Alerts: `IncomingCall`,
`Message`, `Charging`, `DownloadDone`, `TimerDone`.

Each button sends `IslandEvent::Action { id, action }` with an `IslandAction`
such as `PlayPause`, `Stop`, `Accept` or `EndCall`. The island also makes the
change the button promises (pauses the timer, removes a stopped one) so it
responds at once; your app does the real work.

`start_sample_feed()` makes the sample activities move for the demo. Don't
call it in your app.

## Demo controls

The demo and the live preview have one button per event. Each is a single
call you can copy into your app ([`src/demo.rs`](src/demo.rs)):

| Button | The call it makes |
| --- | --- |
| Timer 30 s | `island.show("tea", Activity::Timer { seconds_left: 30, running: true }, cx)` |
| Music | `island.show("player", Activity::Music { title, artist, position: 0, length: 214, playing: true }, cx)` |
| Download | `island.show("assets", Activity::Download { name, percent: 0 }, cx)` |
| Incoming call | `island.alert("call-1", Alert::IncomingCall { name }, cx)` |
| Message | `island.alert("msg-1", Alert::Message { from, text }, cx)` |
| Charging | `island.alert("battery", Alert::Charging { percent: 80 }, cx)` |
| Clear all | `island.clear(cx)` |

In the demo, the timer counts down and the download fills because of
`start_sample_feed()`. In your app, call `show` again with the new value
each time it changes, and `remove` when it ends.

## Keyboard

The island never takes focus by itself, so these work once it's been clicked.

| Key | Action |
| --- | --- |
| Enter, Space | Open or close the card |
| Escape | Close the card, or dismiss an alert (not an incoming call) |
| ← → | Switch between activities |
| Tab | Move between the card's buttons |

## How the window works

- `WindowKind::PopUp` keeps it above other apps with no taskbar button, and
  `focus: false` shows it without taking focus from the app you're using.
- The window is transparent, so only the island is drawn. On Windows the
  window shadow is turned off too.
- The window is resized to fit the island and hidden when it's gone, so it
  doesn't block clicks on the apps below it. On Windows this uses `SetWindowPos`
  directly, because GPUI's own resize brings the window forward.

## Limits

- Tested on Windows 11 only. macOS and Linux use GPUI's resize, which keeps
  a 1 px strip when hidden. Not checked there yet.
- It shows on the primary display. It may also show over fullscreen apps.
- The island takes focus when clicked. It doesn't have a global shortcut.
- Notifications from other apps and system media aren't included: your app
  sends its own events.

## Run and test

```sh
cargo run -p floating-island
cargo test -p floating-island
```

The demo opens a small controls window with the buttons above. Closing it
quits the demo.

The tests drive the real view headlessly: showing and hiding, opening and
closing the card with the mouse and keyboard, the card buttons, switching
activities, accepting a call, and alerts closing by themselves.
