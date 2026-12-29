//! Notification centre: a bell with an unread badge in the title bar, and a
//! panel that slides over the right side of the window with everything that
//! happened while the user was away.
//!
//! Copy this file into your project, then:
//!
//! 1. Call [`init`] once, after `gpui_kit::init(cx)`, to bind the shortcuts.
//! 2. Open a window with `TitleBar::window_options()` and [`NotificationCentre::new`].
//!    Put your own view in the window with [`NotificationCentre::set_content`].
//! 3. Push notifications in with [`NotificationCentre::push`]. When the panel is
//!    closed and Do Not Disturb is off, each one also pops up as a GPUI Kit toast.
//! 4. Subscribe to [`CentreEvent`] to open what the user clicked, run action
//!    buttons, and save read, dismissed and snoozed state if you want it to last.
//!    Replace [`sample_items`] with your own, or call [`NotificationCentre::set_items`].
//!
//! The block does no I/O. Time labels ("4m", "Yesterday") and groups ("Today")
//! are text you give it, so update them with `set_items` if they should change.
//! Snoozing is a timer in the block; it does not survive a restart.

use std::time::Duration;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _, Theme,
    ThemeMode, TitleBar, WindowExt as _,
    badge::Badge,
    button::{Button, ButtonVariants as _},
    h_flex,
    notification::Notification,
    v_flex,
};
use gpui_kit::{
    AnyElement, AnyView, App, Context, ElementId, EventEmitter, FocusHandle, Focusable, FontWeight,
    InteractiveElement as _, IntoElement, KeyBinding, MouseButton, ParentElement as _, Render,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Task, Window,
    actions, div, prelude::FluentBuilder as _, px,
};

const KEY_CONTEXT: &str = "NotificationCentre";
const LIST_CONTEXT: &str = "NotificationList";
const PANEL_WIDTH: f32 = 380.;

actions!(
    notification_centre,
    [
        TogglePanel,
        ClosePanel,
        SelectPrevious,
        SelectNext,
        SelectFirst,
        SelectLast,
        OpenSelected,
        RunAction,
        ToggleRead,
        MarkAllRead,
        Snooze,
        Dismiss,
    ]
);

/// Bind the block's keyboard shortcuts. The letter keys only work while the
/// notification list has focus.
pub fn init(cx: &mut App) {
    let list = Some(LIST_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("alt-n", TogglePanel, Some(KEY_CONTEXT)),
        KeyBinding::new("escape", ClosePanel, Some(KEY_CONTEXT)),
        KeyBinding::new("up", SelectPrevious, list),
        KeyBinding::new("down", SelectNext, list),
        KeyBinding::new("home", SelectFirst, list),
        KeyBinding::new("end", SelectLast, list),
        KeyBinding::new("enter", OpenSelected, list),
        KeyBinding::new("a", RunAction, list),
        KeyBinding::new("r", ToggleRead, list),
        KeyBinding::new("shift-r", MarkAllRead, list),
        KeyBinding::new("s", Snooze, list),
        KeyBinding::new("delete", Dismiss, list),
        KeyBinding::new("backspace", Dismiss, list),
    ]);
}

// ---------------------------------------------------------------------------
// Data: replace with your own notifications.
// ---------------------------------------------------------------------------

/// How long a notification can be snoozed for: the label shown, and the time.
pub const SNOOZE_CHOICES: [(&str, Duration); 3] = [
    ("1 hour", Duration::from_secs(60 * 60)),
    ("4 hours", Duration::from_secs(4 * 60 * 60)),
    ("1 day", Duration::from_secs(24 * 60 * 60)),
];

/// The group new and unsnoozed notifications go into.
pub const NEW_GROUP: &str = "Today";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// Your id for it; events carry it back.
    pub id: SharedString,
    /// Who sent it: shown under the title and as the letter on its tile.
    pub app: SharedString,
    pub title: SharedString,
    pub body: SharedString,
    /// A short label such as "4m" or "Yesterday".
    pub time: SharedString,
    /// Items with the same group next to each other share a heading.
    pub group: SharedString,
    pub read: bool,
    /// The label of its action button, if it has one.
    pub action: Option<SharedString>,
}

impl Item {
    pub fn new(
        id: impl Into<SharedString>,
        app: impl Into<SharedString>,
        title: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            app: app.into(),
            title: title.into(),
            body: SharedString::default(),
            time: "now".into(),
            group: NEW_GROUP.into(),
            read: false,
            action: None,
        }
    }

    pub fn body(mut self, body: impl Into<SharedString>) -> Self {
        self.body = body.into();
        self
    }

    pub fn time(mut self, time: impl Into<SharedString>) -> Self {
        self.time = time.into();
        self
    }

    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = group.into();
        self
    }

    pub fn action(mut self, label: impl Into<SharedString>) -> Self {
        self.action = Some(label.into());
        self
    }

    pub fn read(mut self, read: bool) -> Self {
        self.read = read;
        self
    }
}

/// The notifications the block starts with. Newest first.
pub fn sample_items() -> Vec<Item> {
    vec![
        Item::new("n1", "Builds", "Build #141 failed")
            .body("2 tests failed in parser::tests. The last passing build was #139.")
            .time("4m")
            .action("View log"),
        Item::new("n2", "Chat", "Priya replied in #design")
            .body("\"Looks good, but can we try the darker header in the settings window?\"")
            .time("26m")
            .action("Reply"),
        Item::new("n3", "Meetings", "Design review in 15 minutes")
            .body("Room 3 and online. Notes doc attached.")
            .time("1h")
            .action("Join")
            .read(true),
        Item::new("n4", "Drive", "128 files synced")
            .body("Everything in Projects is up to date.")
            .time("3h")
            .read(true),
        Item::new("n5", "Updates", "Version 2.4 is ready")
            .body("Restart to install. Adds split view and faster search.")
            .time("Yesterday")
            .group("Yesterday")
            .action("Restart"),
        Item::new("n6", "Chat", "Sam shared a file")
            .body("quarterly-report.pdf in #finance")
            .time("Yesterday")
            .group("Yesterday")
            .action("Open")
            .read(true),
        Item::new("n7", "Builds", "Release 2.3.1 published")
            .body("Windows, macOS and Linux builds are live.")
            .time("4d")
            .group("Earlier")
            .read(true),
    ]
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Unread,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CentreEvent {
    /// The user opened a notification (Enter, a click, or its toast). Go to it.
    Opened(SharedString),
    /// The user pressed its action button.
    Action(SharedString),
    ReadChanged {
        id: SharedString,
        read: bool,
    },
    Dismissed(SharedString),
    Snoozed {
        id: SharedString,
        duration: Duration,
    },
    /// Back from snooze, by its timer or by the user.
    Unsnoozed(SharedString),
    DndChanged(bool),
}

struct Snoozed {
    item: Item,
    label: SharedString,
    /// Brings the item back when it fires; dropping it cancels the snooze.
    _timer: Task<()>,
}

pub struct NotificationCentre {
    items: Vec<Item>,
    snoozed: Vec<Snoozed>,
    filter: Filter,
    open: bool,
    dnd: bool,
    /// Index into the visible items.
    selected: usize,
    /// The highlighted choice while the snooze choices show on the selected item.
    snoozing: Option<usize>,
    show_snoozed: bool,
    content: Option<AnyView>,
    scroll: ScrollHandle,
    focus_handle: FocusHandle,
    list_focus: FocusHandle,
}

impl EventEmitter<CentreEvent> for NotificationCentre {}

impl Focusable for NotificationCentre {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl NotificationCentre {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        Self {
            items: sample_items(),
            snoozed: Vec::new(),
            filter: Filter::All,
            open: false,
            dnd: false,
            selected: 0,
            snoozing: None,
            show_snoozed: false,
            content: None,
            scroll: ScrollHandle::new(),
            focus_handle,
            list_focus: cx.focus_handle().tab_stop(true),
        }
    }

    // -- Reading --------------------------------------------------------------

    /// All notifications in the list, newest first. Snoozed ones are not included.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// The notifications the current filter shows.
    pub fn visible(&self) -> Vec<&Item> {
        self.items
            .iter()
            .filter(|item| self.filter == Filter::All || !item.read)
            .collect()
    }

    pub fn snoozed(&self) -> impl Iterator<Item = &Item> {
        self.snoozed.iter().map(|s| &s.item)
    }

    pub fn unread_count(&self) -> usize {
        self.items.iter().filter(|item| !item.read).count()
    }

    pub fn selected(&self) -> Option<&Item> {
        self.visible().get(self.selected).copied()
    }

    pub fn filter(&self) -> Filter {
        self.filter
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn is_dnd(&self) -> bool {
        self.dnd
    }

    pub fn is_snoozing(&self) -> bool {
        self.snoozing.is_some()
    }

    // -- Changing ---------------------------------------------------------------

    /// Your app's view, shown under the title bar.
    pub fn set_content(&mut self, content: impl Into<AnyView>, cx: &mut Context<Self>) {
        self.content = Some(content.into());
        cx.notify();
    }

    pub fn set_items(&mut self, items: Vec<Item>, cx: &mut Context<Self>) {
        self.items = items;
        self.selected = 0;
        self.snoozing = None;
        cx.notify();
    }

    /// Add a notification at the top. Pops up a toast unless the panel is open
    /// or Do Not Disturb is on.
    pub fn push(&mut self, item: Item, window: &mut Window, cx: &mut Context<Self>) {
        let list_focused = self.list_focus.is_focused(window);
        if self.open && list_focused && self.filter_shows(&item) {
            // Keep the same notification selected.
            self.selected += 1;
        }
        if !self.open && !self.dnd {
            self.toast(&item, window, cx);
        }
        self.items.insert(0, item);
        cx.notify();
    }

    pub fn set_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.open_at(open, 0, window, cx);
    }

    pub fn set_dnd(&mut self, dnd: bool, cx: &mut Context<Self>) {
        if self.dnd != dnd {
            self.dnd = dnd;
            cx.emit(CentreEvent::DndChanged(dnd));
            cx.notify();
        }
    }

    pub fn set_filter(&mut self, filter: Filter, cx: &mut Context<Self>) {
        self.filter = filter;
        self.selected = 0;
        self.snoozing = None;
        cx.notify();
    }

    pub fn mark_read(&mut self, id: &str, read: bool, cx: &mut Context<Self>) {
        if let Some(item) = self.items.iter_mut().find(|item| item.id == id)
            && item.read != read
        {
            item.read = read;
            cx.emit(CentreEvent::ReadChanged {
                id: item.id.clone(),
                read,
            });
            self.clamp_selection();
            cx.notify();
        }
    }

    pub fn mark_all_read(&mut self, cx: &mut Context<Self>) {
        let unread: Vec<_> = self
            .items
            .iter()
            .filter(|item| !item.read)
            .map(|item| item.id.clone())
            .collect();
        for id in unread {
            self.mark_read(&id, true, cx);
        }
    }

    pub fn dismiss(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(ix) = self.items.iter().position(|item| item.id == id) {
            let item = self.items.remove(ix);
            self.snoozing = None;
            self.clamp_selection();
            cx.emit(CentreEvent::Dismissed(item.id));
            cx.notify();
        }
    }

    /// Hide a notification for [`SNOOZE_CHOICES`]`[choice]`, then bring it back unread.
    pub fn snooze(&mut self, id: &str, choice: usize, cx: &mut Context<Self>) {
        let Some(ix) = self.items.iter().position(|item| item.id == id) else {
            return;
        };
        let (label, duration) = SNOOZE_CHOICES[choice.min(SNOOZE_CHOICES.len() - 1)];
        let item = self.items.remove(ix);
        let back = item.id.clone();
        let timer = cx.background_executor().timer(duration);
        let task = cx.spawn(async move |this, cx| {
            timer.await;
            _ = this.update(cx, |this, cx| this.unsnooze(&back, cx));
        });
        cx.emit(CentreEvent::Snoozed {
            id: item.id.clone(),
            duration,
        });
        self.snoozed.push(Snoozed {
            item,
            label: format!("for {label}").into(),
            _timer: task,
        });
        self.snoozing = None;
        self.clamp_selection();
        cx.notify();
    }

    /// Bring a snoozed notification back now, unread, at the top.
    pub fn unsnooze(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(ix) = self.snoozed.iter().position(|s| s.item.id == id) {
            let mut item = self.snoozed.remove(ix).item;
            item.read = false;
            item.group = NEW_GROUP.into();
            cx.emit(CentreEvent::Unsnoozed(item.id.clone()));
            self.items.insert(0, item);
            cx.notify();
        }
    }

    /// Open a notification: marks it read and tells your app.
    pub fn open_item(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(id) = self.find(id) else { return };
        self.mark_read(&id, true, cx);
        cx.emit(CentreEvent::Opened(id));
    }

    /// Press a notification's action button, if it has one.
    pub fn run_action(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(item) = self.items.iter().find(|item| item.id == id) else {
            return;
        };
        if item.action.is_some() {
            let id = item.id.clone();
            self.mark_read(&id, true, cx);
            cx.emit(CentreEvent::Action(id));
        }
    }

    // -- Internals --------------------------------------------------------------

    fn find(&self, id: &str) -> Option<SharedString> {
        self.items
            .iter()
            .find(|item| item.id == id)
            .map(|item| item.id.clone())
    }

    fn filter_shows(&self, item: &Item) -> bool {
        self.filter == Filter::All || !item.read
    }

    fn clamp_selection(&mut self) {
        let count = self.visible().len();
        self.selected = self.selected.min(count.saturating_sub(1));
    }

    fn selected_id(&self) -> Option<SharedString> {
        self.selected().map(|item| item.id.clone())
    }

    fn open_at(
        &mut self,
        open: bool,
        selected: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open = open;
        self.snoozing = None;
        if open {
            self.selected = selected;
            self.clamp_selection();
            self.scroll_to_selected();
            self.list_focus.focus(window, cx);
            // Toasts for items now in view are no longer needed.
            for item in &self.items {
                window.remove_notification1::<Self>(ElementId::Name(item.id.clone()), cx);
            }
        } else {
            self.focus_handle.focus(window, cx);
        }
        cx.notify();
    }

    fn toast(&self, item: &Item, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.weak_entity();
        let id = item.id.clone();
        let note = Notification::new()
            .id1::<Self>(ElementId::Name(item.id.clone()))
            .title(item.title.clone())
            .message(item.body.clone())
            .icon(IconName::Bell)
            .on_click(move |_, window, cx| {
                let id = id.clone();
                _ = view.update(cx, |this, cx| {
                    let ix = this.visible().iter().position(|item| item.id == id);
                    this.open_at(true, ix.unwrap_or(0), window, cx);
                });
            });
        window.push_notification(note, cx);
    }

    fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.selected = ix;
        self.clamp_selection();
        self.scroll_to_selected();
        cx.notify();
    }

    /// Scroll the list so the selected row shows. Group headings are rows too.
    fn scroll_to_selected(&self) {
        let visible = self.visible();
        let mut row = 0;
        let mut group: Option<&SharedString> = None;
        for (ix, item) in visible.iter().enumerate() {
            if group != Some(&item.group) {
                group = Some(&item.group);
                row += 1;
            }
            if ix == self.selected {
                self.scroll.scroll_to_item(row);
                return;
            }
            row += 1;
        }
    }

    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Some(choice) = self.snoozing {
            let n = SNOOZE_CHOICES.len() as isize;
            self.snoozing = Some((choice as isize + delta).rem_euclid(n) as usize);
            cx.notify();
            return;
        }
        let next = (self.selected as isize + delta).max(0) as usize;
        self.select(next, cx);
    }

    fn on_close(&mut self, _: &ClosePanel, window: &mut Window, cx: &mut Context<Self>) {
        if self.snoozing.is_some() {
            self.snoozing = None;
            cx.notify();
        } else if self.open {
            self.open_at(false, 0, window, cx);
        } else {
            cx.propagate();
        }
    }

    fn on_open_selected(&mut self, _: &OpenSelected, _: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected_id() else { return };
        match self.snoozing {
            Some(choice) => self.snooze(&id, choice, cx),
            None => self.open_item(&id, cx),
        }
    }

    // -- Rendering --------------------------------------------------------------

    fn render_title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let dark = theme.is_dark();
        let unread = self.unread_count();
        let badge_color = if self.dnd {
            theme.muted_foreground
        } else {
            theme.red
        };
        TitleBar::new().child(
            h_flex()
                .w_full()
                .pr_2()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child("Acme Studio"),
                )
                .child(div().flex_1())
                .child(
                    // Stop the title bar from starting a window drag here.
                    h_flex()
                        .gap_1()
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
                        )
                        .child(
                            Button::new("dnd")
                                .ghost()
                                .small()
                                .label("DND")
                                .selected(self.dnd)
                                .tooltip(if self.dnd {
                                    "Do Not Disturb is on"
                                } else {
                                    "Do Not Disturb"
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_dnd(!this.dnd, cx);
                                })),
                        )
                        .child(
                            Badge::new().count(unread).max(9).color(badge_color).child(
                                Button::new("bell")
                                    .ghost()
                                    .small()
                                    .icon(IconName::Bell)
                                    .selected(self.open)
                                    .accessibility_label(format!("Notifications, {unread} unread"))
                                    .tooltip("Notifications (Alt+N)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_at(!this.open, 0, window, cx);
                                    })),
                            ),
                        ),
                ),
        )
    }

    fn render_panel(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let unread = self.unread_count();
        let width = px(PANEL_WIDTH).min(window.viewport_size().width);
        let filter_button = |id: usize, label: &'static str, filter: Filter| {
            Button::new(("filter", id))
                .ghost()
                .small()
                .label(label)
                .selected(self.filter == filter)
                .rounded(theme.radius_full())
                .on_click(cx.listener(move |this, _, _, cx| this.set_filter(filter, cx)))
        };

        v_flex()
            .id("panel")
            .occlude()
            .absolute()
            .top_0()
            .right_0()
            .bottom_0()
            .w(width)
            .bg(theme.background)
            .border_l_1()
            .border_color(theme.border)
            .shadow_lg()
            .child(
                h_flex()
                    .h(px(48.))
                    .flex_none()
                    .pl_4()
                    .pr_2()
                    .gap_1()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        h_flex()
                            .flex_1()
                            .gap_2()
                            .items_baseline()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Notifications"),
                            )
                            .when(unread > 0, |this| {
                                this.child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(format!("{unread} unread")),
                                )
                            }),
                    )
                    .child(
                        Button::new("mark-all")
                            .ghost()
                            .small()
                            .icon(IconName::Check)
                            .tooltip("Mark all read (Shift+R)")
                            .disabled(unread == 0)
                            .on_click(cx.listener(|this, _, _, cx| this.mark_all_read(cx))),
                    )
                    .child(
                        Button::new("close-panel")
                            .ghost()
                            .small()
                            .icon(IconName::Close)
                            .tooltip("Close (Esc)")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_at(false, 0, window, cx);
                            })),
                    ),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_1()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(filter_button(0, "All", Filter::All))
                    .child(filter_button(1, "Unread", Filter::Unread)),
            )
            .when(self.dnd, |this| {
                this.child(
                    div()
                        .flex_none()
                        .px_4()
                        .py_2()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .bg(theme.muted)
                        .border_b_1()
                        .border_color(theme.border)
                        .child("Do Not Disturb is on. New notifications arrive here quietly."),
                )
            })
            .child(self.render_list(window, cx))
    }

    fn render_list(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let visible = self.visible();
        let list_focused = self.list_focus.is_focused(window);
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut group: Option<&SharedString> = None;
        for (ix, item) in visible.iter().enumerate() {
            if group != Some(&item.group) {
                group = Some(&item.group);
                rows.push(self.render_group_head(ix, item.group.clone(), cx));
            }
            let row = ItemRow {
                ix,
                item,
                selected: ix == self.selected,
                list_focused,
                snoozing: (ix == self.selected).then_some(self.snoozing).flatten(),
            };
            rows.push(row.render(cx));
        }
        if visible.is_empty() {
            let text = if self.filter == Filter::Unread && !self.items.is_empty() {
                "No unread notifications"
            } else {
                "You're all caught up"
            };
            let theme = cx.theme();
            rows.push(
                v_flex()
                    .py_16()
                    .px_6()
                    .gap_2()
                    .items_center()
                    .text_color(theme.muted_foreground)
                    .child(Icon::new(IconName::Inbox).large())
                    .child(
                        div()
                            .text_color(theme.foreground)
                            .font_weight(FontWeight::MEDIUM)
                            .child(text),
                    )
                    .child(
                        div()
                            .text_sm()
                            .child("New notifications will show up here."),
                    )
                    .into_any_element(),
            );
        }
        if !self.snoozed.is_empty() {
            rows.push(self.render_snoozed(cx));
        }

        div()
            .id("list")
            .key_context(LIST_CONTEXT)
            .track_focus(&self.list_focus)
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &SelectFirst, _, cx| {
                this.snoozing = None;
                this.select(0, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLast, _, cx| {
                this.snoozing = None;
                this.select(usize::MAX, cx);
            }))
            .on_action(cx.listener(Self::on_open_selected))
            .on_action(cx.listener(|this, _: &RunAction, _, cx| {
                if let Some(id) = this.selected_id() {
                    this.run_action(&id, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleRead, _, cx| {
                if let Some(item) = this.selected() {
                    let (id, read) = (item.id.clone(), item.read);
                    this.mark_read(&id, !read, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &MarkAllRead, _, cx| this.mark_all_read(cx)))
            .on_action(cx.listener(|this, _: &Snooze, _, cx| {
                if this.selected().is_some() {
                    this.snoozing = Some(0);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &Dismiss, _, cx| {
                if let Some(id) = this.selected_id() {
                    this.dismiss(&id, cx);
                }
            }))
            .flex_1()
            .min_h_0()
            .pb_2()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children(rows)
    }

    fn render_group_head(
        &self,
        first: usize,
        group: SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        h_flex()
            .h(px(32.))
            .pl_4()
            .pr_2()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.muted_foreground)
            .child(div().flex_1().child(group.clone()))
            .child(
                Button::new(("clear", first))
                    .ghost()
                    .xsmall()
                    .label("Clear")
                    .tooltip("Dismiss this group")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let ids: Vec<_> = this
                            .visible()
                            .iter()
                            .filter(|item| item.group == group)
                            .map(|item| item.id.clone())
                            .collect();
                        for id in ids {
                            this.dismiss(&id, cx);
                        }
                    })),
            )
            .into_any_element()
    }

    fn render_snoozed(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        v_flex()
            .mt_2()
            .border_t_1()
            .border_color(theme.border)
            .child(
                div().px_2().py_1().child(
                    Button::new("show-snoozed")
                        .ghost()
                        .small()
                        .icon(if self.show_snoozed {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        })
                        .label(format!("Snoozed ({})", self.snoozed.len()))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_snoozed = !this.show_snoozed;
                            cx.notify();
                        })),
                ),
            )
            .when(self.show_snoozed, |this| {
                this.children(self.snoozed.iter().enumerate().map(|(ix, s)| {
                    let id = s.item.id.clone();
                    h_flex()
                        .gap_2()
                        .pl_4()
                        .pr_3()
                        .py_1()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(s.item.title.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(s.label.clone()),
                        )
                        .child(
                            Button::new(("unsnooze", ix))
                                .outline()
                                .xsmall()
                                .label("Unsnooze")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.unsnooze(&id, cx);
                                })),
                        )
                }))
            })
            .into_any_element()
    }
}

/// One notification in the list.
struct ItemRow<'a> {
    ix: usize,
    item: &'a Item,
    selected: bool,
    list_focused: bool,
    snoozing: Option<usize>,
}

impl ItemRow<'_> {
    fn render(self, cx: &mut Context<NotificationCentre>) -> AnyElement {
        let theme = cx.theme();
        let Self {
            ix,
            item,
            selected,
            list_focused,
            snoozing,
        } = self;
        let tile = tile_color(&item.app, cx);
        let id = item.id.clone();
        // Row buttons skip Tab: the list's own keys reach every one of them.
        let tool = |name: &'static str, icon: IconName, tooltip: &'static str| {
            Button::new((name, ix))
                .ghost()
                .xsmall()
                .icon(icon)
                .tooltip(tooltip)
                .tab_stop(false)
        };

        h_flex()
            .id(("item", ix))
            .group("item")
            .relative()
            .items_start()
            .gap_3()
            .pl_4()
            .pr_3()
            .py_2p5()
            .hover(|s| s.bg(theme.secondary_hover))
            .when(selected, |this| {
                this.bg(theme.accent).when(list_focused, |this| {
                    this.border_l_2().border_color(theme.ring)
                })
            })
            .on_click(cx.listener({
                let id = id.clone();
                move |this, _, window, cx| {
                    this.select(ix, cx);
                    this.list_focus.focus(window, cx);
                    this.open_item(&id, cx);
                }
            }))
            .child(
                div()
                    .size(px(32.))
                    .flex_none()
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(tile.opacity(0.15))
                    .text_color(tile)
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .child(item.app.chars().next().unwrap_or('?').to_string()),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(if item.read {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::SEMIBOLD
                            })
                            .when(item.read, |this| this.text_color(theme.muted_foreground))
                            .child(item.title.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(item.app.clone()),
                    )
                    .when(!item.body.is_empty(), |this| {
                        this.child(
                            div()
                                .mt_0p5()
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .line_clamp(2)
                                .child(item.body.clone()),
                        )
                    })
                    .when_some(item.action.clone(), |this, label| {
                        let id = id.clone();
                        this.child(
                            h_flex().mt_2().child(
                                Button::new(("act", ix))
                                    .primary()
                                    .xsmall()
                                    .label(label)
                                    .tooltip("A")
                                    .tab_stop(false)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.run_action(&id, cx);
                                    })),
                            ),
                        )
                    })
                    .when_some(snoozing, |this, choice| {
                        let id = id.clone();
                        this.child(
                            h_flex()
                                .mt_2()
                                .gap_1()
                                .flex_wrap()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .mr_1()
                                        .child("Snooze for"),
                                )
                                .children(SNOOZE_CHOICES.iter().enumerate().map(
                                    |(k, (label, _))| {
                                        let id = id.clone();
                                        Button::new(("snooze-for", k))
                                            .outline()
                                            .xsmall()
                                            .label(*label)
                                            .selected(k == choice)
                                            .tab_stop(false)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.snooze(&id, k, cx);
                                            }))
                                    },
                                )),
                        )
                    }),
            )
            .child(
                v_flex()
                    .flex_none()
                    .items_end()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(item.time.clone()),
                    )
                    .child(
                        div()
                            .size(px(8.))
                            .rounded_full()
                            .when(!item.read, |this| this.bg(theme.primary)),
                    ),
            )
            .child(
                // Row tools: on the selected row, and on hover. Bottom right, clear of the time.
                h_flex()
                    .absolute()
                    .bottom_2()
                    .right_2()
                    .p_0p5()
                    .gap_0p5()
                    .rounded(theme.radius)
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .when(!selected, |this| {
                        this.invisible().group_hover("item", |s| s.visible())
                    })
                    .child(
                        tool(
                            "read",
                            if item.read {
                                IconName::EyeOff
                            } else {
                                IconName::Check
                            },
                            if item.read {
                                "Mark unread (R)"
                            } else {
                                "Mark read (R)"
                            },
                        )
                        .on_click(cx.listener({
                            let (id, read) = (id.clone(), item.read);
                            move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.mark_read(&id, !read, cx);
                            }
                        })),
                    )
                    .child(
                        tool("snooze", IconName::Moon, "Snooze (S)").on_click(cx.listener(
                            move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.select(ix, cx);
                                this.snoozing = if this.snoozing.is_some() {
                                    None
                                } else {
                                    Some(0)
                                };
                            },
                        )),
                    )
                    .child(
                        tool("dismiss", IconName::Close, "Dismiss (Delete)").on_click(cx.listener(
                            move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.dismiss(&id, cx);
                            },
                        )),
                    ),
            )
            .into_any_element()
    }
}

/// A theme colour picked from the app name, so each app keeps its colour.
fn tile_color(app: &str, cx: &App) -> gpui_kit::Hsla {
    let theme = cx.theme();
    let colors = [
        theme.blue,
        theme.green,
        theme.yellow,
        theme.magenta,
        theme.cyan,
    ];
    let sum: usize = app.bytes().map(usize::from).sum();
    colors[sum % colors.len()]
}

impl Render for NotificationCentre {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        v_flex()
            .id("notification-centre")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &TogglePanel, window, cx| {
                this.open_at(!this.open, 0, window, cx);
            }))
            .on_action(cx.listener(Self::on_close))
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(self.render_title_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    // Your app goes here: see `set_content`.
                    .children(self.content.clone())
                    .when(self.open, |this| {
                        this.child(div().id("scrim").absolute().inset_0().on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                this.open_at(false, 0, window, cx);
                            }),
                        ))
                        .child(self.render_panel(window, cx))
                    }),
            )
    }
}
