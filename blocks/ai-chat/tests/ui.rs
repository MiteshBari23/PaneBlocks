use std::{cell::RefCell, rc::Rc, time::Duration};

use ai_chat::{AiChat, ChatEvent, Message, Role, Status};
use gpui_kit::component::TitleBar;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, SharedString, TestAppContext, Window,
    WindowBounds, WindowOptions, px, size,
};

/// The shortcut for `key` with Cmd on macOS and Ctrl elsewhere.
fn key(key: &str) -> String {
    let modifier = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    format!("{modifier}-{key}")
}

type Events = Rc<RefCell<Vec<ChatEvent>>>;

struct Harness {
    window: AnyWindowHandle,
    view: Entity<AiChat>,
    events: Events,
}

impl Harness {
    async fn open(cx: &mut TestAppContext) -> Self {
        let events = Events::default();
        let sink = events.clone();
        let (window, view) = cx
            .update(|cx| {
                gpui_kit::init(cx);
                ai_chat::init(cx);
                let bounds = Bounds::new(Default::default(), size(px(1000.), px(700.)));
                let options = WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..TitleBar::window_options()
                };
                gpui_kit::open_window(options, cx, move |window, cx| {
                    let view = cx.new(|cx| AiChat::new(window, cx));
                    cx.subscribe(&view, move |_, event: &ChatEvent, _| {
                        sink.borrow_mut().push(event.clone());
                    })
                    .detach();
                    view
                })
            })
            .await
            .expect("open window");
        let harness = Self {
            window,
            view,
            events,
        };
        harness.step(cx, |_, _| {});
        harness
    }

    /// Run `f`, then draw and let deferred work finish, as the next frames of a real window would.
    fn step(&self, cx: &mut TestAppContext, f: impl FnOnce(&mut Window, &mut App)) {
        cx.update_window(self.window, |_, window, cx| {
            f(window, cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(self.window, |_, window, cx| window.render_frame(cx))
            .unwrap();
    }

    fn press(&self, cx: &mut TestAppContext, keys: &str) {
        self.step(cx, |window, cx| window.press(keys, cx));
    }

    fn input(&self, cx: &mut TestAppContext, text: &str) {
        self.step(cx, |window, cx| window.input(text, cx));
    }

    fn click(&self, cx: &mut TestAppContext, id: impl Into<gpui_kit::ElementId>) {
        // Let fades and the scroller settle, so the button is where it will be clicked.
        cx.executor().advance_clock(Duration::from_secs(1));
        self.step(cx, |_, _| {});
        let id = id.into();
        self.step(cx, |window, cx| window.click(id, cx));
    }

    /// Open a chat from the history, as clicking it does.
    fn open_chat(&self, cx: &mut TestAppContext, id: &str) {
        let view = self.view.clone();
        self.step(cx, |window, cx| {
            view.update(cx, |chat, cx| chat.select_chat(id, window, cx))
        });
    }

    /// Type `text` and press Enter.
    fn send(&self, cx: &mut TestAppContext, text: &str) {
        self.input(cx, text);
        self.press(cx, "enter");
    }

    fn update(
        &self,
        cx: &mut TestAppContext,
        f: impl FnOnce(&mut AiChat, &mut gpui_kit::Context<AiChat>),
    ) {
        self.step(cx, |_, cx| self.view.update(cx, f));
    }

    fn messages(&self, cx: &mut TestAppContext) -> Vec<Message> {
        cx.read(|cx| self.view.read(cx).messages().to_vec())
    }

    fn last(&self, cx: &mut TestAppContext) -> Message {
        self.messages(cx).pop().expect("a message")
    }

    fn current(&self, cx: &mut TestAppContext) -> Option<String> {
        cx.read(|cx| self.view.read(cx).current_chat().map(|c| c.id.to_string()))
    }

    fn take_events(&self) -> Vec<ChatEvent> {
        std::mem::take(&mut self.events.borrow_mut())
    }
}

fn sent(chat: &str, text: &str) -> ChatEvent {
    ChatEvent::Send {
        chat: chat.into(),
        text: text.into(),
        attachments: Vec::new(),
        model: "balanced".into(),
    }
}

#[gpui_kit::test]
async fn enter_sends_and_the_reply_streams_in(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    assert_eq!(app.current(cx), None, "starts on a new chat");
    app.send(cx, "Hello there");

    assert_eq!(app.take_events(), [sent("chat-1", "Hello there")]);
    let chat = cx.read(|cx| app.view.read(cx).chats()[0].clone());
    assert_eq!(
        (chat.id.as_ref(), chat.title.as_ref()),
        ("chat-1", "Hello there")
    );
    assert_eq!(app.messages(cx)[0], Message::user("Hello there"));
    assert_eq!(app.last(cx).status, Status::Thinking);

    app.update(cx, |chat, cx| chat.push_reply("chat-1", "Hi, ", cx));
    app.update(cx, |chat, cx| chat.push_reply("chat-1", "**you**.", cx));
    assert_eq!(app.last(cx).status, Status::Streaming);
    app.update(cx, |chat, cx| chat.finish_reply("chat-1", cx));
    assert_eq!(app.last(cx), Message::assistant("Hi, **you**."));
}

#[gpui_kit::test]
async fn shift_enter_adds_a_line_and_blank_text_is_not_sent(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.press(cx, "enter");
    app.input(cx, "   ");
    app.press(cx, "enter");
    assert!(app.take_events().is_empty());

    app.update(cx, |_, _| {});
    app.send(cx, "one");
    app.update(cx, |chat, cx| chat.finish_reply("chat-1", cx));
    app.input(cx, "first");
    app.press(cx, "shift-enter");
    app.send(cx, "second");
    assert_eq!(app.take_events()[1], sent("chat-1", "first\nsecond"));
}

#[gpui_kit::test]
async fn escape_stops_the_reply_and_late_pieces_are_ignored(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.send(cx, "Tell me a story");
    app.update(cx, |chat, cx| chat.push_reply("chat-1", "Once upon", cx));
    app.press(cx, "escape");
    app.update(cx, |chat, cx| chat.push_reply("chat-1", " a time", cx));
    app.update(cx, |chat, cx| chat.finish_reply("chat-1", cx));

    let last = app.last(cx);
    assert_eq!(
        (last.text.as_str(), last.status),
        ("Once upon", Status::Stopped)
    );
    assert_eq!(
        app.take_events()[1],
        ChatEvent::Stop {
            chat: "chat-1".into()
        }
    );

    // Nothing is replying now, so Escape and the Stop button do nothing more.
    app.press(cx, "escape");
    assert!(app.take_events().is_empty());
}

#[gpui_kit::test]
async fn cannot_send_while_a_reply_is_coming(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.send(cx, "first");
    app.send(cx, "second");
    assert_eq!(app.messages(cx).len(), 2);
    assert_eq!(app.take_events().len(), 1);
}

#[gpui_kit::test]
async fn retry_asks_again_for_the_last_reply(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.send(cx, "Pick a number");
    app.update(cx, |chat, cx| {
        chat.fail_reply("chat-1", "network error", cx)
    });
    assert_eq!(app.last(cx).status, Status::Failed("network error".into()));
    app.take_events();

    app.click(cx, ("retry", 1usize));
    assert_eq!(app.take_events(), [sent("chat-1", "Pick a number")]);
    assert_eq!(app.messages(cx).len(), 2, "the failed reply is replaced");
    assert_eq!(app.last(cx).status, Status::Thinking);
}

#[gpui_kit::test]
async fn up_edits_the_last_message_and_resends_it(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.send(cx, "Capital of Frnace?");
    app.update(cx, |chat, cx| {
        chat.push_reply("chat-1", "Did you mean France?", cx)
    });
    app.update(cx, |chat, cx| chat.finish_reply("chat-1", cx));
    app.take_events();

    // With text in the box, Up only moves the cursor.
    app.input(cx, "draft");
    app.press(cx, "up");
    assert!(!cx.read(|cx| app.view.read(cx).is_editing()));
    app.press(cx, &key("a"));
    app.press(cx, "backspace");

    app.press(cx, "up");
    assert!(cx.read(|cx| app.view.read(cx).is_editing()));
    // The composer now holds the old text: select it all and type over it.
    app.press(cx, &key("a"));
    app.send(cx, "Capital of France?");

    assert_eq!(app.take_events(), [sent("chat-1", "Capital of France?")]);
    let texts: Vec<_> = app
        .messages(cx)
        .into_iter()
        .map(|m| (m.role, m.text))
        .collect();
    assert_eq!(
        texts,
        [
            (Role::User, "Capital of France?".into()),
            (Role::Assistant, String::new())
        ]
    );
}

#[gpui_kit::test]
async fn escape_cancels_an_edit(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.send(cx, "Hi");
    app.update(cx, |chat, cx| chat.finish_reply("chat-1", cx));
    app.click(cx, ("edit", 0usize));
    assert!(cx.read(|cx| app.view.read(cx).is_editing()));
    app.press(cx, "escape");
    assert!(!cx.read(|cx| app.view.read(cx).is_editing()));
    assert_eq!(app.messages(cx).len(), 2, "nothing was resent");
}

#[gpui_kit::test]
async fn history_keys_switch_chats_and_new_chat_starts_fresh(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.press(cx, "alt-down");
    assert_eq!(app.current(cx).as_deref(), Some("sample-1"));
    app.press(cx, "alt-down");
    assert_eq!(app.current(cx).as_deref(), Some("sample-2"));
    app.press(cx, "alt-up");
    app.press(cx, "alt-up");
    assert_eq!(app.current(cx), None);
    app.press(cx, "alt-up");
    assert_eq!(app.current(cx), None, "stops at the top");

    app.open_chat(cx, "sample-3");
    assert_eq!(app.current(cx).as_deref(), Some("sample-3"));
    app.press(cx, &key("n"));
    assert_eq!(app.current(cx), None);
    assert!(app.messages(cx).is_empty());
}

#[gpui_kit::test]
async fn replies_land_in_their_own_chat(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.send(cx, "Slow question");
    app.open_chat(cx, "sample-2");
    app.update(cx, |chat, cx| chat.push_reply("chat-1", "Answer", cx));
    app.update(cx, |chat, cx| chat.finish_reply("chat-1", cx));

    assert!(
        !app.last(cx).text.contains("Answer"),
        "the open chat is unchanged"
    );
    let chat = cx.read(|cx| app.view.read(cx).chat("chat-1").unwrap().clone());
    assert_eq!(chat.messages.last().unwrap(), &Message::assistant("Answer"));
}

#[gpui_kit::test]
async fn deleting_a_chat_removes_it_and_tells_the_app(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.open_chat(cx, "sample-2");
    let view = app.view.clone();
    app.step(cx, |window, cx| {
        view.update(cx, |chat, cx| chat.delete_current(window, cx))
    });

    assert_eq!(
        app.take_events(),
        [ChatEvent::Delete {
            chat: "sample-2".into()
        }]
    );
    assert_eq!(app.current(cx), None);
    let ids: Vec<_> = cx.read(|cx| {
        app.view
            .read(cx)
            .chats()
            .iter()
            .map(|c| c.id.to_string())
            .collect()
    });
    assert_eq!(ids, ["sample-1", "sample-3", "sample-4"]);
}

#[gpui_kit::test]
async fn attachments_and_model_go_with_the_message(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.click(cx, "attach");
    assert_eq!(app.take_events(), [ChatEvent::Attach]);
    app.update(cx, |chat, cx| chat.add_attachment("notes.md", cx));
    app.update(cx, |chat, cx| chat.set_model(2, cx));
    app.send(cx, "Summarise this");

    assert_eq!(
        app.take_events(),
        [
            ChatEvent::ModelChanged("deep".into()),
            ChatEvent::Send {
                chat: "chat-1".into(),
                text: "Summarise this".into(),
                attachments: vec![SharedString::from("notes.md")],
                model: "deep".into(),
            },
        ]
    );
    assert!(cx.read(|cx| app.view.read(cx).attachments().is_empty()));
}

#[gpui_kit::test]
async fn a_suggestion_sends_itself(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.click(cx, ("suggestion", 0usize));
    assert_eq!(app.take_events(), [sent("chat-1", ai_chat::SUGGESTIONS[0])]);
}

#[gpui_kit::test]
async fn the_theme_button_switches_light_and_dark(cx: &mut TestAppContext) {
    use gpui_kit::component::ActiveTheme as _;
    let app = Harness::open(cx).await;
    let dark = cx.read(|cx| cx.theme().is_dark());
    app.click(cx, "theme");
    assert_eq!(cx.read(|cx| cx.theme().is_dark()), !dark);
    app.click(cx, "theme");
    assert_eq!(cx.read(|cx| cx.theme().is_dark()), dark);
}
