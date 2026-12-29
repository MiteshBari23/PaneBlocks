//! AI chat: a chat window with a history of past chats on the left.
//!
//! Copy this file into your project, then:
//!
//! 1. Call [`init`] once, after `gpui_kit::init(cx)`, to bind the shortcuts.
//! 2. Open a window with `TitleBar::window_options()` and [`AiChat::new`].
//! 3. Subscribe to [`ChatEvent`]. On [`ChatEvent::Send`], call your AI model and
//!    stream its answer back with [`AiChat::push_reply`], then
//!    [`AiChat::finish_reply`] (or [`AiChat::fail_reply`] if the request fails).
//! 4. Load saved chats with [`AiChat::set_chats`] and save them from
//!    [`AiChat::chats`]. Replace [`sample_chats`], [`MODELS`] and [`SUGGESTIONS`].
//!
//! The block does no I/O: it never calls a model or touches the disk. Replies
//! are Markdown; code blocks get a Copy button. Coloured code needs GPUI Kit's
//! `syntect` feature.

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _, Theme, ThemeMode, TitleBar,
    button::{Button, ButtonVariants as _},
    clipboard::Clipboard,
    h_flex,
    input::{InputEvent, Textarea, TextareaState},
    menu::DropdownMenu as _,
    message_scroller::{MessageScroller, MessageScrollerState},
    sidebar::{Sidebar, SidebarGroup, SidebarMenu, SidebarMenuItem, SidebarToggleButton},
    spinner::Spinner,
    text::TextView,
    v_flex,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle,
    Focusable, FontWeight, InteractiveElement as _, IntoElement, KeyBinding, KeyDownEvent,
    MouseButton, ParentElement as _, Render, SharedString, Styled as _, Subscription, WeakEntity,
    Window, actions, div, prelude::FluentBuilder as _, px,
};

const KEY_CONTEXT: &str = "AiChat";

/// Below this window width the history is hidden.
const COMPACT_WIDTH: f32 = 680.;

actions!(
    ai_chat,
    [NewChat, ToggleHistory, PreviousChat, NextChat, EditLast]
);

/// Cmd on macOS, Ctrl elsewhere.
macro_rules! shortcut {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $key)
        } else {
            concat!("ctrl-", $key)
        }
    };
}

/// Bind the block's keyboard shortcuts. Enter, Shift+Enter and Escape are
/// handled by the chat itself.
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(shortcut!("n"), NewChat, Some(KEY_CONTEXT)),
        KeyBinding::new(shortcut!("b"), ToggleHistory, Some(KEY_CONTEXT)),
        KeyBinding::new("alt-up", PreviousChat, Some(KEY_CONTEXT)),
        KeyBinding::new("alt-down", NextChat, Some(KEY_CONTEXT)),
        // Ahead of the text box's own Up, which runs when there is nothing to edit.
        KeyBinding::new("up", EditLast, Some("AiChat > Input")),
    ]);
}

// ---------------------------------------------------------------------------
// Data: replace with your own models, prompts and saved chats.
// ---------------------------------------------------------------------------

/// The models in the picker: the id your code receives, and the label shown.
pub const MODELS: [(&str, &str); 3] =
    [("balanced", "Balanced"), ("fast", "Fast"), ("deep", "Deep")];

/// Prompts offered on an empty chat. Clicking one sends it.
pub const SUGGESTIONS: [&str; 4] = [
    "Read a file line by line in Rust",
    "Explain a borrow checker error",
    "Write a unit test for a date parser",
    "Summarise my notes in five bullets",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

/// Where a reply is. User messages are always `Done`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Done,
    /// Sent, nothing back yet.
    Thinking,
    Streaming,
    /// The user pressed Stop; the text so far is kept.
    Stopped,
    Failed(SharedString),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub role: Role,
    /// Markdown for replies, plain text for the user's messages.
    pub text: String,
    /// File names attached to a user message.
    pub attachments: Vec<SharedString>,
    pub status: Status,
}

impl Message {
    pub fn user(text: impl Into<String>) -> Self {
        Self {
            role: Role::User,
            text: text.into(),
            attachments: Vec::new(),
            status: Status::Done,
        }
    }

    pub fn assistant(text: impl Into<String>) -> Self {
        Self {
            role: Role::Assistant,
            text: text.into(),
            attachments: Vec::new(),
            status: Status::Done,
        }
    }

    fn is_pending(&self) -> bool {
        matches!(self.status, Status::Thinking | Status::Streaming)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chat {
    /// Your id for the chat. New chats get `chat-1`, `chat-2`, …
    pub id: SharedString,
    pub title: SharedString,
    /// The history heading it sits under, such as "Today". Chats are shown in
    /// order, with a heading wherever the group changes.
    pub group: SharedString,
    pub messages: Vec<Message>,
}

/// Sample history. Load your saved chats with [`AiChat::set_chats`] instead.
pub fn sample_chats() -> Vec<Chat> {
    let chat = |id: &str, title: &str, group: &str, messages: Vec<Message>| Chat {
        id: id.into(),
        title: title.into(),
        group: group.into(),
        messages,
    };
    vec![
        chat(
            "sample-1",
            "Read a file line by line",
            "Today",
            vec![
                Message::user("How do I read a file line by line in Rust?"),
                Message::assistant(
                    "Use `BufReader` with `lines()`. It reads in chunks, so large files are fine:\n\n\
                     ```rust\n\
                     use std::fs::File;\n\
                     use std::io::{BufRead, BufReader};\n\n\
                     fn main() -> std::io::Result<()> {\n    \
                         let file = File::open(\"notes.txt\")?;\n    \
                         for line in BufReader::new(file).lines() {\n        \
                             println!(\"{}\", line?);\n    \
                         }\n    \
                         Ok(())\n\
                     }\n\
                     ```\n\n\
                     - `lines()` gives a `Result` per line, because reading can fail halfway.\n\
                     - If the file fits in memory, `std::fs::read_to_string` is simpler.",
                ),
            ],
        ),
        chat(
            "sample-2",
            "Packing list for a weekend trip",
            "Yesterday",
            vec![
                Message::user("Packing list for two days of hiking?"),
                Message::assistant(
                    "**Wear:** boots, socks, a warm layer, a rain jacket.\n\n\
                     **Carry:** water, snacks, a map, a head torch, a small first-aid kit.",
                ),
            ],
        ),
        chat(
            "sample-3",
            "Why does this value not live long enough?",
            "Previous 7 days",
            vec![
                Message::user("Why do I get \"borrowed value does not live long enough\"?"),
                Message::assistant(
                    "A reference outlives the value it points to. Usually the value is created \
                     inside a block or loop and dropped at its end, while the reference is kept \
                     outside. Move the value out of the block, or store an owned copy.",
                ),
            ],
        ),
        chat(
            "sample-4",
            "Weekly report summary",
            "Previous 7 days",
            vec![
                Message::user("Summarise: shipped search, fixed login bug, hired a designer."),
                Message::assistant(
                    "This week the team shipped search, fixed the login bug and hired a designer.",
                ),
            ],
        ),
    ]
}

// ---------------------------------------------------------------------------
// Events
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum ChatEvent {
    /// Ask your model for a reply to `chat`, then stream it back with
    /// [`AiChat::push_reply`]. Also sent for Retry and after an edit; read the
    /// whole conversation from [`AiChat::chat`] if your model needs it.
    Send {
        chat: SharedString,
        text: SharedString,
        attachments: Vec<SharedString>,
        model: SharedString,
    },
    /// The user stopped the reply to `chat`: cancel your request.
    Stop {
        chat: SharedString,
    },
    /// Open your file picker, then call [`AiChat::add_attachment`].
    Attach,
    /// The user deleted `chat`: remove it from your storage.
    Delete {
        chat: SharedString,
    },
    ModelChanged(SharedString),
}

// ---------------------------------------------------------------------------
// View
// ---------------------------------------------------------------------------

pub struct AiChat {
    chats: Vec<Chat>,
    /// `None` is a new chat that has no messages yet, so it isn't in the history.
    current: Option<usize>,
    model: usize,
    attachments: Vec<SharedString>,
    /// The composer holds the last user message, to resend in its place.
    editing: bool,
    history_hidden: bool,
    next_id: usize,
    input: Entity<TextareaState>,
    scroller: Entity<MessageScrollerState>,
    /// The chat and message count the scroller was last told about.
    shown: (SharedString, usize),
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ChatEvent> for AiChat {}

impl Focusable for AiChat {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl AiChat {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 8)
                .submit_on_enter(true)
                .placeholder("Message…")
        });
        let scroller = cx.new(|cx| MessageScrollerState::new(0, cx));
        let subscriptions = vec![
            cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
                // Shift+Enter has already inserted a new line.
                if let InputEvent::PressEnter { shift, secondary } = event
                    && (!shift || *secondary)
                {
                    this.submit(window, cx);
                }
            }),
            cx.observe(&scroller, |_, _, cx| cx.notify()),
        ];
        input.update(cx, |input, cx| input.focus(window, cx));
        let mut chat = Self {
            chats: Vec::new(),
            current: None,
            model: 0,
            attachments: Vec::new(),
            editing: false,
            history_hidden: false,
            next_id: 1,
            input,
            scroller,
            shown: (SharedString::default(), 0),
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        chat.set_chats(sample_chats(), cx);
        chat
    }

    // -- Reading --------------------------------------------------------------

    pub fn chats(&self) -> &[Chat] {
        &self.chats
    }

    pub fn chat(&self, id: &str) -> Option<&Chat> {
        self.chats.iter().find(|chat| chat.id == id)
    }

    /// The open chat, or `None` for a new chat with no messages yet.
    pub fn current_chat(&self) -> Option<&Chat> {
        self.current.map(|ix| &self.chats[ix])
    }

    /// The open chat's messages.
    pub fn messages(&self) -> &[Message] {
        self.current_chat().map_or(&[], |chat| &chat.messages)
    }

    pub fn model(&self) -> &'static str {
        MODELS[self.model].0
    }

    pub fn attachments(&self) -> &[SharedString] {
        &self.attachments
    }

    pub fn is_editing(&self) -> bool {
        self.editing
    }

    pub fn is_history_hidden(&self) -> bool {
        self.history_hidden
    }

    /// Whether `chat` is waiting for or receiving a reply.
    pub fn is_replying(&self, chat: &str) -> bool {
        self.chat(chat)
            .and_then(|chat| chat.messages.last())
            .is_some_and(Message::is_pending)
    }

    fn current_id(&self) -> SharedString {
        self.current_chat()
            .map(|chat| chat.id.clone())
            .unwrap_or_default()
    }

    fn replying(&self) -> bool {
        self.messages().last().is_some_and(Message::is_pending)
    }

    // -- Your model talks to the chat through these --------------------------

    /// Replace the history, for example with chats loaded from disk. Opens a new chat.
    pub fn set_chats(&mut self, chats: Vec<Chat>, cx: &mut Context<Self>) {
        self.chats = chats;
        self.current = None;
        self.sync(cx);
    }

    /// Add the next piece of a reply to `chat`. Ignored once the user has stopped it.
    pub fn push_reply(&mut self, chat: &str, piece: &str, cx: &mut Context<Self>) {
        if let Some(reply) = self.pending_reply(chat) {
            reply.text.push_str(piece);
            reply.status = Status::Streaming;
            self.sync(cx);
        }
    }

    /// The reply to `chat` is complete.
    pub fn finish_reply(&mut self, chat: &str, cx: &mut Context<Self>) {
        if let Some(reply) = self.pending_reply(chat) {
            reply.status = Status::Done;
            self.sync(cx);
        }
    }

    /// The request for `chat` failed. Shows `error` with a Retry button.
    pub fn fail_reply(
        &mut self,
        chat: &str,
        error: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        if let Some(reply) = self.pending_reply(chat) {
            reply.status = Status::Failed(error.into());
            self.sync(cx);
        }
    }

    /// Add a file name to the message being written, after [`ChatEvent::Attach`].
    pub fn add_attachment(&mut self, name: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.attachments.push(name.into());
        cx.notify();
    }

    fn pending_reply(&mut self, chat: &str) -> Option<&mut Message> {
        self.chats
            .iter_mut()
            .find(|c| c.id == chat)?
            .messages
            .last_mut()
            .filter(|m| m.role == Role::Assistant && m.is_pending())
    }

    // -- What the user does ---------------------------------------------------

    /// Send the composer's text, or resend it in place of the message being edited.
    pub fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().trim().to_string();
        if text.is_empty() || self.replying() {
            return;
        }
        if self.editing {
            self.editing = false;
            if let Some(ix) = self.current
                && let Some(last_user) = self.chats[ix]
                    .messages
                    .iter()
                    .rposition(|m| m.role == Role::User)
            {
                self.chats[ix].messages.truncate(last_user);
                // Rows above the end changed, so the scroller must measure them again.
                self.shown.0 = SharedString::default();
            }
        }
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        let attachments = std::mem::take(&mut self.attachments);
        self.send(text, attachments, cx);
    }

    /// Send `text` in the open chat, starting the chat if it is new.
    pub fn send(&mut self, text: String, attachments: Vec<SharedString>, cx: &mut Context<Self>) {
        let ix = match self.current {
            Some(ix) => ix,
            None => {
                let id: SharedString = format!("chat-{}", self.next_id).into();
                self.next_id += 1;
                self.chats.insert(
                    0,
                    Chat {
                        id,
                        title: title_for(&text),
                        group: "Today".into(),
                        messages: Vec::new(),
                    },
                );
                self.current = Some(0);
                0
            }
        };
        let chat = &mut self.chats[ix];
        chat.messages.push(Message {
            attachments: attachments.clone(),
            ..Message::user(text.clone())
        });
        chat.messages.push(Message {
            status: Status::Thinking,
            ..Message::assistant("")
        });
        cx.emit(ChatEvent::Send {
            chat: chat.id.clone(),
            text: text.into(),
            attachments,
            model: self.model().into(),
        });
        self.sync(cx);
    }

    /// Stop the reply in the open chat, keeping what has arrived.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        let id = self.current_id();
        if let Some(reply) = self.pending_reply(&id) {
            if reply.status == Status::Thinking {
                reply.text = String::new();
            }
            reply.status = Status::Stopped;
            cx.emit(ChatEvent::Stop { chat: id });
            self.sync(cx);
        }
    }

    /// Ask again for the last reply in the open chat.
    pub fn retry(&mut self, cx: &mut Context<Self>) {
        let Some(ix) = self.current else { return };
        let messages = &mut self.chats[ix].messages;
        if messages
            .last()
            .is_none_or(|m| m.role != Role::Assistant || m.is_pending())
        {
            return;
        }
        messages.pop();
        let Some(user) = messages.pop() else { return };
        self.send(user.text, user.attachments, cx);
    }

    /// Put the last user message back in the composer, to change and resend it.
    pub fn edit_last(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.replying() {
            return;
        }
        let Some(last) = self
            .messages()
            .iter()
            .rfind(|m| m.role == Role::User)
            .cloned()
        else {
            return;
        };
        self.editing = true;
        self.attachments = last.attachments;
        self.input.update(cx, |input, cx| {
            input.set_value(last.text, window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    fn cancel_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = false;
        self.attachments.clear();
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    pub fn new_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open(None, window, cx);
    }

    pub fn select_chat(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let ix = self.chats.iter().position(|chat| chat.id == id);
        if ix.is_some() {
            self.open(ix, window, cx);
        }
    }

    /// Delete the open chat and start a new one.
    pub fn delete_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.current else { return };
        let chat = self.chats.remove(ix);
        self.current = None;
        cx.emit(ChatEvent::Delete { chat: chat.id });
        self.open(None, window, cx);
    }

    pub fn set_model(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < MODELS.len() && ix != self.model {
            self.model = ix;
            cx.emit(ChatEvent::ModelChanged(MODELS[ix].0.into()));
            cx.notify();
        }
    }

    fn open(&mut self, ix: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing {
            self.cancel_edit(window, cx);
        }
        self.current = ix;
        self.input.update(cx, |input, cx| input.focus(window, cx));
        self.sync(cx);
    }

    /// Move through the history; `step` is -1 for up, 1 for down. A new chat sits above the first.
    fn step_chat(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let position = self.current.map_or(-1, |ix| ix as isize) + step;
        if (-1..self.chats.len() as isize).contains(&position) {
            let ix = usize::try_from(position).ok();
            self.open(ix, window, cx);
        }
    }

    /// Tell the scroller what changed: a new chat resets it, new messages are
    /// appended, and the last row is measured again as its reply grows.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let id = self.current_id();
        let count = self.messages().len();
        let (shown_id, shown_count) = std::mem::replace(&mut self.shown, (id.clone(), count));
        self.scroller.update(cx, |scroller, cx| {
            if shown_id != id || count < shown_count {
                scroller.reset(count, cx);
            } else if count > shown_count {
                scroller.append(count - shown_count, cx);
            }
            if count > 0 {
                scroller.remeasure_items(count - 1..count, cx);
            }
        });
        cx.notify();
    }

    /// Escape stops a reply or cancels an edit, before anything else sees it.
    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.key != "escape" || key.modifiers.modified() {
            return;
        }
        if self.replying() {
            self.stop(cx);
        } else if self.editing {
            self.cancel_edit(window, cx);
        } else {
            return;
        }
        cx.stop_propagation();
    }

    /// ↑ in an empty text box edits the last message; otherwise it moves the cursor as usual.
    fn on_edit_last(&mut self, _: &EditLast, window: &mut Window, cx: &mut Context<Self>) {
        let has_sent = self.messages().iter().any(|m| m.role == Role::User);
        if has_sent && !self.replying() && self.input.read(cx).value().is_empty() {
            self.edit_last(window, cx);
        } else {
            cx.propagate();
        }
    }

    // -- Rendering --------------------------------------------------------------

    fn render_title_bar(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = cx.theme().is_dark();
        TitleBar::new().child(
            h_flex()
                .w_full()
                .pr_2()
                .gap_2()
                .when(!compact, |this| {
                    this.child(
                        // Stop the title bar from starting a window drag here.
                        div()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(
                                SidebarToggleButton::new()
                                    .accessibility_label("Toggle chat history")
                                    .collapsed(self.history_hidden)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.history_hidden = !this.history_hidden;
                                        cx.notify();
                                    })),
                            ),
                    )
                })
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child("Assistant"),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            Button::new("theme")
                                .ghost()
                                .small()
                                .icon(if dark { IconName::Sun } else { IconName::Moon })
                                .tooltip(if dark { "Light theme" } else { "Dark theme" })
                                .on_click(move |_, window, cx| {
                                    let mode = if dark {
                                        ThemeMode::Light
                                    } else {
                                        ThemeMode::Dark
                                    };
                                    Theme::change(mode, Some(window), cx);
                                }),
                        ),
                ),
        )
    }

    fn render_history(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut groups: Vec<(SharedString, Vec<SidebarMenuItem>)> = Vec::new();
        for (ix, chat) in self.chats.iter().enumerate() {
            let item = SidebarMenuItem::new(chat.title.clone())
                .id(ElementId::Name(chat.id.clone()))
                .active(self.current == Some(ix))
                .on_click(cx.listener(move |this, _, window, cx| this.open(Some(ix), window, cx)));
            match groups.last_mut() {
                Some((group, items)) if *group == chat.group => items.push(item),
                _ => groups.push((chat.group.clone(), vec![item])),
            }
        }
        Sidebar::new("history")
            .w(px(240.))
            .header(
                Button::new("new-chat")
                    .outline()
                    .w_full()
                    .icon(IconName::Plus)
                    .label("New chat")
                    .on_click(cx.listener(|this, _, window, cx| this.new_chat(window, cx))),
            )
            .children(groups.into_iter().map(|(group, items)| {
                SidebarGroup::new(group).child(SidebarMenu::new().children(items))
            }))
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.weak_entity();
        h_flex()
            .h(px(44.))
            .flex_none()
            .px_4()
            .gap_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(
                        self.current_chat()
                            .map_or(SharedString::from("New chat"), |chat| chat.title.clone()),
                    ),
            )
            .when(self.current.is_some(), |this| {
                this.child(
                    Button::new("chat-menu")
                        .ghost()
                        .small()
                        .icon(IconName::Ellipsis)
                        .accessibility_label("Chat options")
                        .dropdown_menu(move |menu, _, _| {
                            let view = view.clone();
                            menu.item(
                                gpui_kit::component::menu::PopupMenuItem::new("Delete chat")
                                    .icon(IconName::Delete)
                                    .danger()
                                    .on_click(move |_, window, cx| {
                                        _ = view.update(cx, |this, cx| {
                                            this.delete_current(window, cx);
                                        });
                                    }),
                            )
                        }),
                )
            })
    }

    fn render_empty(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .gap_4()
            .p_6()
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("How can I help?"),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .justify_center()
                    .gap_2()
                    .max_w(px(520.))
                    .children(SUGGESTIONS.iter().enumerate().map(|(ix, prompt)| {
                        Button::new(("suggestion", ix))
                            .outline()
                            .label(*prompt)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.send(SUGGESTIONS[ix].into(), Vec::new(), cx);
                            }))
                    })),
            )
    }

    fn render_thread(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let messages = std::rc::Rc::new(self.messages().to_vec());
        let chat_id = self.current_id();
        let view = cx.weak_entity();
        let replying = self.replying();
        let last_user = messages.iter().rposition(|m| m.role == Role::User);
        let last = messages.len().saturating_sub(1);
        div().flex_1().min_h_0().child(
            MessageScroller::new("thread", self.scroller.clone(), move |ix, _, cx| {
                let Some(message) = messages.get(ix) else {
                    return div().into_any_element();
                };
                let row = Row {
                    message,
                    ix,
                    chat: &chat_id,
                    view: &view,
                    can_edit: !replying && Some(ix) == last_user,
                    can_retry: !replying && ix == last,
                };
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .px_6()
                    .child(div().w_full().max_w(px(720.)).child(row.render(cx)))
                    .into_any_element()
            })
            .with_list_style(gpui_kit::StyleRefinement::default().pt_5())
            .with_row_style(gpui_kit::StyleRefinement::default().pb_4())
            .with_bottom_fade(cx.theme().background),
        )
    }

    fn render_composer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let replying = self.replying();
        let view = cx.weak_entity();
        let model = self.model;
        div().w_full().flex().justify_center().px_6().pb_4().child(
            v_flex()
                .w_full()
                .max_w(px(720.))
                .gap_2()
                .p_2()
                .rounded(theme.radius_lg * 1.5)
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .when(self.editing, |this| {
                    this.child(
                        div()
                            .px_1()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Editing your last message. Enter resends it, Esc cancels."),
                    )
                })
                .when(!self.attachments.is_empty(), |this| {
                    this.child(h_flex().flex_wrap().gap_1().children(
                        self.attachments.iter().enumerate().map(|(ix, name)| {
                            h_flex()
                                .gap_1()
                                .pl_2()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(theme.border)
                                .bg(theme.muted)
                                .text_xs()
                                .child(IconName::File)
                                .child(name.clone())
                                .child(
                                    Button::new(("remove-attachment", ix))
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Close)
                                        .accessibility_label(format!("Remove {name}"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.attachments.remove(ix);
                                            cx.notify();
                                        })),
                                )
                        }),
                    ))
                })
                .child(Textarea::new(&self.input).appearance(false))
                .child(
                    h_flex()
                        .gap_1()
                        .child(
                            Button::new("attach")
                                .ghost()
                                .small()
                                .icon(IconName::Plus)
                                .tooltip("Attach a file")
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(ChatEvent::Attach))),
                        )
                        .child(
                            Button::new("model")
                                .ghost()
                                .small()
                                .label(MODELS[model].1)
                                .dropdown_caret(true)
                                .accessibility_label("Model")
                                .dropdown_menu(move |mut menu, _, _| {
                                    for (ix, (_, label)) in MODELS.iter().enumerate() {
                                        let view = view.clone();
                                        menu = menu.item(
                                            gpui_kit::component::menu::PopupMenuItem::new(*label)
                                                .checked(ix == model)
                                                .on_click(move |_, _, cx| {
                                                    _ = view.update(cx, |this, cx| {
                                                        this.set_model(ix, cx);
                                                    });
                                                }),
                                        );
                                    }
                                    menu
                                }),
                        )
                        .child(div().flex_1())
                        .child(if replying {
                            Button::new("stop")
                                .primary()
                                .small()
                                .icon(IconName::Square)
                                .rounded(theme.radius_full())
                                .tooltip("Stop (Esc)")
                                .on_click(cx.listener(|this, _, _, cx| this.stop(cx)))
                        } else {
                            Button::new("send")
                                .primary()
                                .small()
                                .icon(IconName::ArrowUp)
                                .rounded(theme.radius_full())
                                .tooltip("Send (Enter)")
                                .disabled(self.input.read(cx).value().trim().is_empty())
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.submit(window, cx)),
                                )
                        }),
                ),
        )
    }
}

/// One message in the thread.
struct Row<'a> {
    message: &'a Message,
    ix: usize,
    chat: &'a SharedString,
    view: &'a WeakEntity<AiChat>,
    can_edit: bool,
    can_retry: bool,
}

impl Row<'_> {
    fn render(self, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let message = self.message;
        let text: SharedString = message.text.clone().into();
        let copy = Clipboard::new(("copy", self.ix))
            .value(text.clone())
            .tooltip("Copy");

        if message.role == Role::User {
            let view = self.view.clone();
            return v_flex()
                .items_end()
                .gap_1()
                .when(!message.attachments.is_empty(), |this| {
                    this.child(
                        h_flex()
                            .gap_1()
                            .children(message.attachments.iter().map(|name| {
                                h_flex()
                                    .gap_1()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(theme.radius)
                                    .border_1()
                                    .border_color(theme.border)
                                    .text_xs()
                                    .child(IconName::File)
                                    .child(name.clone())
                            })),
                    )
                })
                .child(
                    div()
                        .max_w(px(520.))
                        .px_4()
                        .py_2()
                        .rounded(theme.radius_lg * 1.5)
                        .bg(theme.muted)
                        .child(text),
                )
                .child(h_flex().gap_1().child(copy).when(self.can_edit, |this| {
                    this.child(
                        Button::new(("edit", self.ix))
                            .ghost()
                            .xsmall()
                            .label("Edit")
                            .tooltip("Edit and resend (↑)")
                            .on_click(move |_, window, cx| {
                                _ = view.update(cx, |this, cx| this.edit_last(window, cx));
                            }),
                    )
                }))
                .into_any_element();
        }

        let retry = || {
            let view = self.view.clone();
            Button::new(("retry", self.ix))
                .ghost()
                .xsmall()
                .icon(IconName::RotateCw)
                .label("Retry")
                .on_click(move |_, _, cx| {
                    _ = view.update(cx, |this, cx| this.retry(cx));
                })
        };
        let body = match &message.status {
            Status::Thinking => h_flex()
                .gap_2()
                .text_color(theme.muted_foreground)
                .child(Spinner::new().small())
                .child("Thinking…")
                .into_any_element(),
            Status::Failed(error) => h_flex()
                .gap_2()
                .p_3()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.danger)
                .text_color(theme.danger)
                .child(IconName::CircleAlert)
                .child(
                    div()
                        .flex_1()
                        .child(format!("Couldn't get a reply: {error}")),
                )
                .child(retry().outline())
                .into_any_element(),
            _ => TextView::markdown(
                ElementId::NamedInteger(format!("reply-{}", self.chat).into(), self.ix as u64),
                text,
            )
            .selectable(true)
            .stream_fade(message.status == Status::Streaming)
            .code_block_actions(|block, _, _| {
                Clipboard::new("copy-code")
                    .value(block.code())
                    .tooltip("Copy code")
            })
            .into_any_element(),
        };
        let done = matches!(message.status, Status::Done | Status::Stopped);
        v_flex()
            .gap_1()
            .child(body)
            .when(message.status == Status::Stopped, |this| {
                this.child(
                    div()
                        .text_xs()
                        .italic()
                        .text_color(theme.muted_foreground)
                        .child("Stopped"),
                )
            })
            .when(done, |this| {
                this.child(
                    h_flex()
                        .gap_1()
                        .when(!message.text.is_empty(), |this| this.child(copy))
                        .when(self.can_retry, |this| this.child(retry())),
                )
            })
            .into_any_element()
    }
}

/// A history title from the first message: its first line, cut at about 40 characters.
fn title_for(text: &str) -> SharedString {
    let line = text.lines().next().unwrap_or_default();
    match line.char_indices().nth(40) {
        Some((cut, _)) => format!("{}…", line[..cut].trim_end()).into(),
        None => line.to_string().into(),
    }
}

impl Render for AiChat {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compact = window.viewport_size().width < px(COMPACT_WIDTH);
        let show_history = !compact && !self.history_hidden;
        let empty = self.messages().is_empty();

        v_flex()
            .id("ai-chat")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .capture_key_down(cx.listener(Self::on_key_down))
            .on_action(cx.listener(Self::on_edit_last))
            .on_action(cx.listener(|this, _: &NewChat, window, cx| this.new_chat(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleHistory, _, cx| {
                this.history_hidden = !this.history_hidden;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &PreviousChat, window, cx| {
                this.step_chat(-1, window, cx);
            }))
            .on_action(cx.listener(|this, _: &NextChat, window, cx| this.step_chat(1, window, cx)))
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_title_bar(compact, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .when(show_history, |this| this.child(self.render_history(cx)))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(self.render_header(cx))
                            .map(|this| {
                                if empty {
                                    this.child(self.render_empty(cx))
                                } else {
                                    this.child(self.render_thread(cx))
                                }
                            })
                            .child(self.render_composer(cx)),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::title_for;

    #[test]
    fn titles_are_the_first_line_cut_short() {
        assert_eq!(title_for("Hello\nsecond line"), "Hello");
        assert_eq!(
            title_for("An unusually long first message that keeps going on"),
            "An unusually long first message that kee…"
        );
        assert_eq!(title_for("Ünïcödé is fine"), "Ünïcödé is fine");
    }
}
