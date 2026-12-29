# AI chat

A chat window for an AI assistant, with past chats on the left. Replies stream
in word by word as Markdown, and code blocks have their language coloured and
a Copy button. You can stop a reply, retry it, or edit your last message and
resend it. Works from the keyboard; the sun/moon button in the title bar switches
between light and dark.

The block is one file: [`src/ai_chat.rs`](src/ai_chat.rs). It never calls a
model or touches the disk: it tells your app what the user asked, and your app
streams the answer back in. [`src/main.rs`](src/main.rs) opens it.

## Use it in your app

1. Add GPUI Kit with the `syntect` feature, which colours code in replies:
   `gpui-kit = { version = "=1.1.0", features = ["syntect"] }`. Without it,
   code shows in one colour.
2. Copy `src/ai_chat.rs` into your project and call `ai_chat::init(cx)` once.
3. Call your model on `Send` and stream the answer back:

```rust
cx.subscribe(&chat, |chat, event: &ChatEvent, cx| match event {
    ChatEvent::Send { chat: id, text, attachments, model } => {
        // Start your request here. As pieces arrive:
        chat.update(cx, |chat, cx| chat.push_reply(id, "Hello", cx));
        // When it ends:
        chat.update(cx, |chat, cx| chat.finish_reply(id, cx));
        // Or if it fails:
        // chat.update(cx, |chat, cx| chat.fail_reply(id, "network error", cx));
    }
    ChatEvent::Stop { chat: id } => { /* cancel the request for this chat */ }
    ChatEvent::Attach => { /* open your file picker, then call add_attachment(name) */ }
    ChatEvent::Delete { chat: id } => { /* remove the chat from your storage */ }
    ChatEvent::ModelChanged(model) => {}
})
.detach();
```

`Send` is also sent for Retry and after an edit. It carries the new message;
if your model needs the whole conversation, read it with `chat.read(cx).chat(id)`.
Replies go to the chat they were asked in, even if the user has opened another
one meanwhile.

| Method | What it does |
| --- | --- |
| `push_reply(chat, piece)` | Adds text to the reply. Ignored after the user pressed Stop. |
| `finish_reply(chat)` | The reply is complete: shows Copy and Retry. |
| `fail_reply(chat, error)` | Shows the error with a Retry button. |
| `is_replying(chat)` | Whether a reply is still coming, for example to stop streaming early. |
| `add_attachment(name)` | Adds a file chip to the message being written. |
| `set_chats(chats)` / `chats()` | Load saved chats and read them back to save. |
| `send`, `stop`, `retry`, `edit_last`, `new_chat`, `select_chat`, `delete_current`, `set_model` | What the buttons and keys do, if you want to call them yourself. |

Replace `sample_chats()`, `MODELS` (the id your code gets and the label shown)
and `SUGGESTIONS` (the prompts on an empty chat) with your own.

[`src/demo.rs`](src/demo.rs) is a pretend model that answers with canned text
for the demo and the live preview. You don't need it: your model goes where
`main.rs` calls `connect_sample_model`. In the demo, ask for something **long**
to try scrolling while a reply streams, or type **fail** to see an error.

## Keyboard

| Key | Action |
| --- | --- |
| Enter | Send |
| Shift+Enter | New line |
| Escape | Stop the reply, or cancel an edit |
| ↑ (in an empty box) | Edit your last message |
| Ctrl+N (Cmd+N on macOS) | New chat |
| Alt+↑ / Alt+↓ | Previous or next chat in the history |
| Ctrl+B (Cmd+B) | Show or hide the history |
| Tab | Move between buttons: suggestions, Copy, Retry, Edit, attach, model, Send, theme |

## Limits

- Attachments are file names only; reading the files is up to your app.
- No rename, search or pinning in the history, and no images or voice input.
- History titles come from the first message. Change `title_for` to name them differently.
- Below 680 px wide the history is hidden.
- `syntect` adds about 2.5 MB (compressed) to a browser build.

## Run and test

```sh
cargo run -p ai-chat
cargo test -p ai-chat
```

The tests drive the real view headlessly: sending with Enter, Shift+Enter for
a new line, streaming, Stop and late pieces being ignored, Retry after an
error, editing with ↑, switching and deleting chats, replies landing in their
own chat, attachments and the model going with the message, and suggestions.
