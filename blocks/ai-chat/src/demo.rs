//! A pretend AI model for the demo and the browser preview. Not part of the
//! block: in your app, call your real model where `connect_sample_model` does.

use std::time::Duration;

use gpui_kit::{App, Entity};

use crate::{AiChat, ChatEvent};

/// Answer every [`ChatEvent::Send`] with a canned reply, streamed word by word.
/// Typing "fail" shows the error state; "Attach" adds a sample file name.
pub fn connect_sample_model(chat: &Entity<AiChat>, cx: &mut App) {
    cx.subscribe(chat, |chat, event: &ChatEvent, cx| match event {
        ChatEvent::Attach => chat.update(cx, |chat, cx| {
            let name = ["notes.md", "error.log", "main.rs"][chat.attachments().len() % 3];
            chat.add_attachment(name, cx);
        }),
        ChatEvent::Send { chat: id, text, .. } => {
            let (chat, id, text) = (chat.downgrade(), id.clone(), text.clone());
            cx.spawn(async move |cx| {
                let timer = cx.background_executor().clone();
                timer.timer(Duration::from_millis(600)).await;
                if text.to_lowercase().contains("fail") {
                    _ = chat.update(cx, |chat, cx| chat.fail_reply(&id, "network error", cx));
                    return;
                }
                for piece in sample_reply(&text).split_inclusive(char::is_whitespace) {
                    timer.timer(Duration::from_millis(30)).await;
                    // Stop when the user pressed Stop or the window closed.
                    let replying = chat
                        .update(cx, |chat, cx| {
                            chat.push_reply(&id, piece, cx);
                            chat.is_replying(&id)
                        })
                        .unwrap_or(false);
                    if !replying {
                        return;
                    }
                }
                _ = chat.update(cx, |chat, cx| chat.finish_reply(&id, cx));
            })
            .detach();
        }
        _ => {}
    })
    .detach();
}

fn sample_reply(question: &str) -> String {
    if question.to_lowercase().contains("file") {
        return "Use `BufReader` with `lines()`. It reads in chunks, so large files are fine:\n\n\
                ```rust\n\
                use std::fs::File;\n\
                use std::io::{BufRead, BufReader};\n\n\
                fn main() -> std::io::Result<()> {\n    \
                    for line in BufReader::new(File::open(\"notes.txt\")?).lines() {\n        \
                        println!(\"{}\", line?);\n    \
                    }\n    \
                    Ok(())\n\
                }\n\
                ```\n\n\
                - `lines()` gives a `Result` per line, because reading can fail halfway.\n\
                - If the file fits in memory, `std::fs::read_to_string` is simpler."
            .into();
    }
    let long = (1..=8)
        .map(|n| format!("**Step {n}.** A longer sample reply, so you can scroll up while it streams and see the *jump to latest* button."))
        .collect::<Vec<_>>()
        .join("\n\n");
    if question.to_lowercase().contains("long") {
        return long;
    }
    format!(
        "This is a sample answer to *{question}*.\n\n\
         In your app this text comes from your model, pushed in piece by piece with \
         `push_reply`. Ask for something **long** to try scrolling while a reply streams, \
         or include the word *fail* to see an error."
    )
}
