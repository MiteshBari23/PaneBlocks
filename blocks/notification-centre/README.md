# Notification centre

A bell in the title bar with an unread badge, and a panel that slides over the
right side of the window with everything that happened while the user was
away. Notifications are grouped (Today, Yesterday, …) and can be opened, marked
read or unread, snoozed, dismissed, or acted on with their own button. Do Not
Disturb keeps new ones quiet. When the panel is closed, a new notification also
pops up as a GPUI Kit toast; clicking the toast opens the panel on it.

The block is one file: [`src/notification_centre.rs`](src/notification_centre.rs).
It does no I/O: your app pushes notifications in and gets events back.
[`src/main.rs`](src/main.rs) opens it.

## Use it in your app

1. Copy `src/notification_centre.rs` into your project and call
   `notification_centre::init(cx)` once.
2. Open it as your window's view and put your own view inside it:

```rust
let centre = cx.new(|cx| NotificationCentre::new(window, cx));
centre.update(cx, |centre, cx| centre.set_content(my_view, cx));
```

3. Push notifications in, from a build, a sync, a chat:

```rust
centre.update(cx, |centre, cx| {
    centre.push(
        Item::new("build-142", "Builds", "Build #142 failed")
            .body("1 test failed in lexer::tests")
            .action("View log"),
        window,
        cx,
    )
});
```

4. Act on what the user does:

```rust
cx.subscribe(&centre, |_, event: &CentreEvent, cx| match event {
    CentreEvent::Opened(id) => { /* go to it */ }
    CentreEvent::Action(id) => { /* its button: View log, Reply, Restart… */ }
    CentreEvent::ReadChanged { id, read } => {}
    CentreEvent::Dismissed(id) => {}
    CentreEvent::Snoozed { id, duration } | CentreEvent::Unsnoozed(id) => {}
    CentreEvent::DndChanged(on) => {}
})
.detach();
```

| Method | What it does |
| --- | --- |
| `push(item)` | Adds a notification at the top, with a toast unless the panel is open or DND is on. |
| `set_items(items)` / `items()` | Load saved notifications, or refresh their time labels; read them back to save. |
| `unread_count()` | For a badge elsewhere, such as a tray icon. |
| `set_open`, `set_dnd`, `set_filter` | Open the panel, turn DND on, show only unread. |
| `mark_read`, `mark_all_read`, `dismiss`, `snooze`, `unsnooze`, `open_item`, `run_action` | What the buttons and keys do, if you want to call them yourself. |

Replace `sample_items()` and `SNOOZE_CHOICES` with your own. The title bar
shows "Acme Studio": change it in `render_title_bar`.

[`src/demo.rs`](src/demo.rs) is the window content for the demo and the live
preview, with buttons that send sample notifications. You don't need it.

## Keyboard

| Key | Action |
| --- | --- |
| Alt+N | Open or close the panel |
| ↑ / ↓, Home / End | Move through notifications |
| Enter | Open it (marks it read) |
| A | Press its action button |
| R | Mark read or unread |
| Shift+R | Mark all read |
| S | Snooze: ↑ / ↓ pick how long, Enter confirms |
| Delete or Backspace | Dismiss |
| Escape | Close the snooze choices, then the panel |
| Tab | Move between the title bar buttons, the panel buttons, filters and the list |

## Limits

- Time labels ("4m", "Yesterday") and groups are text you set; they don't
  update by themselves. Call `set_items` to refresh them.
- Snoozing is a timer in the block, so it does not survive a restart. Save
  snoozed items from the `Snoozed` event if it should.
- Notifications from the operating system are not shown here, and the block
  doesn't send OS notifications either (GPUI Kit's `Notification::system()` does).
- No per-app settings page and no search.
- The panel overlays your view and takes the full width in narrow windows.

## Run and test

```sh
cargo run -p notification-centre
cargo test -p notification-centre
```

The tests drive the real view headlessly: opening and closing with Alt+N,
the bell and Escape, moving with the arrows, opening and marking read,
dismissing, action buttons, snoozing and the timer bringing it back, the
Unread filter, new notifications arriving while the panel is open, and
Do Not Disturb.
