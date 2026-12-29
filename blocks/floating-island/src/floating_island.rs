//! Floating island: a pill at the top of the screen for live activity (a timer,
//! music, a download, a call). Click it to open a card with controls; alerts
//! (an incoming call, a message) open by themselves. With nothing to show it
//! shrinks away and disappears.
//!
//! Your app drives it:
//! - `show(id, Activity)` adds or updates an activity, `remove(id)` ends it.
//! - `alert(id, Alert)` shows a one-off event for a few seconds.
//! - Subscribe to `IslandEvent::Action` to act on its buttons.
//!
//! This file is only the view. Making it a transparent, always-on-top window is
//! up to your app: see `main.rs` in this crate. Its icons come from the full
//! Lucide set, so run the app with `gpui_kit::assets::AllAssets`.

use std::time::Duration;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, ClickEvent, Context, Div, EventEmitter,
    FocusHandle, Focusable, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Pixels, Render, Role, SharedString, SpringAnimation, SpringConfig,
    StatefulInteractiveElement as _, Styled as _, Task, Window, div, px, relative,
};

/// Something going on that stays in the island until you `remove` it.
#[derive(Clone, Debug, PartialEq)]
pub enum Activity {
    Timer {
        seconds_left: u32,
        running: bool,
    },
    Music {
        title: SharedString,
        artist: SharedString,
        position: u32,
        length: u32,
        playing: bool,
    },
    Download {
        name: SharedString,
        percent: u32,
    },
    Call {
        name: SharedString,
        seconds: u32,
        muted: bool,
    },
}

/// A one-off event. It opens the island by itself, then closes after a few
/// seconds; an incoming call stays until it's answered or declined.
#[derive(Clone, Debug, PartialEq)]
pub enum Alert {
    IncomingCall {
        name: SharedString,
    },
    Message {
        from: SharedString,
        text: SharedString,
    },
    Charging {
        percent: u32,
    },
    DownloadDone {
        name: SharedString,
    },
    TimerDone,
}

impl Alert {
    fn closes_after(&self) -> Option<Duration> {
        match self {
            Self::IncomingCall { .. } => None,
            Self::Message { .. } | Self::DownloadDone { .. } => Some(Duration::from_secs(4)),
            Self::Charging { .. } => Some(Duration::from_secs(3)),
            Self::TimerDone => Some(Duration::from_secs(6)),
        }
    }
}

/// A button pressed in the island. The `id` in `IslandEvent::Action` says
/// which activity or alert it belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IslandAction {
    PlayPause,
    AddMinute,
    Stop,
    Previous,
    Next,
    Cancel,
    ShowInFolder,
    Mute,
    EndCall,
    Accept,
    Decline,
    Reply,
    Open,
    Dismiss,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IslandEvent {
    Action {
        id: SharedString,
        action: IslandAction,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IslandMode {
    Hidden,
    Compact,
    Expanded,
    Alert,
}

/// Under-damped, so it overshoots a little: that is the "pop".
const SPRING: SpringConfig = SpringConfig::new(420., 22., 1.);
/// Space above the island, and room below it for its shadow.
const TOP: Pixels = px(8.);
const SHADOW: Pixels = px(16.);
/// How long the shrink-away animation plays before the island is gone.
const HIDE_AFTER: Duration = Duration::from_millis(350);

pub struct FloatingIsland {
    activities: Vec<(SharedString, Activity)>,
    /// Index of the activity in the pill; the next one shows as a bubble.
    main: usize,
    expanded: bool,
    alert: Option<(SharedString, Alert)>,
    /// Whether anything is drawn: stays true while the island shrinks away.
    on_screen: bool,
    /// Last size drawn, kept while shrinking away.
    last_size: (Pixels, Pixels, Pixels),
    content_key: (IslandMode, SharedString),
    content_count: usize,
    focus_handle: FocusHandle,
    _alert_timer: Task<()>,
    _hide_timer: Task<()>,
    _sample_feed: Task<()>,
}

impl EventEmitter<IslandEvent> for FloatingIsland {}

impl Focusable for FloatingIsland {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl FloatingIsland {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            activities: Vec::new(),
            main: 0,
            expanded: false,
            alert: None,
            on_screen: false,
            last_size: (px(280.), px(36.), px(18.)),
            content_key: (IslandMode::Hidden, SharedString::default()),
            content_count: 0,
            // A Tab stop, so the keyboard can reach the island where it can take focus.
            focus_handle: cx.focus_handle().tab_stop(true),
            _alert_timer: Task::ready(()),
            _hide_timer: Task::ready(()),
            _sample_feed: Task::ready(()),
        }
    }

    /// Adds an activity, or updates the one with the same `id`.
    pub fn show(
        &mut self,
        id: impl Into<SharedString>,
        activity: Activity,
        cx: &mut Context<Self>,
    ) {
        let id = id.into();
        match self.activities.iter_mut().find(|(other, _)| *other == id) {
            Some((_, existing)) => *existing = activity,
            None => {
                self.activities.insert(0, (id, activity));
                // Newest first, but an open card keeps showing what the user is looking at.
                self.main = if self.expanded { self.main + 1 } else { 0 };
            }
        }
        self.changed(cx);
    }

    pub fn remove(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(index) = self.activities.iter().position(|(other, _)| other == id) else {
            return;
        };
        self.activities.remove(index);
        if index < self.main {
            self.main -= 1;
        }
        self.main = self.main.min(self.activities.len().saturating_sub(1));
        if self.activities.is_empty() {
            self.expanded = false;
        }
        self.changed(cx);
    }

    /// While a call is ringing, other alerts are dropped so the call isn't lost.
    pub fn alert(&mut self, id: impl Into<SharedString>, alert: Alert, cx: &mut Context<Self>) {
        let ringing = matches!(self.alert, Some((_, Alert::IncomingCall { .. })));
        if ringing && !matches!(alert, Alert::IncomingCall { .. }) {
            return;
        }
        self._alert_timer = match alert.closes_after() {
            Some(wait) => cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                this.update(cx, |this, cx| this.end_alert(cx)).ok();
            }),
            None => Task::ready(()),
        };
        self.alert = Some((id.into(), alert));
        self.changed(cx);
    }

    /// Removes every activity and alert: the island disappears.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.activities.clear();
        self.alert = None;
        self.expanded = false;
        self.changed(cx);
    }

    pub fn mode(&self) -> IslandMode {
        if self.alert.is_some() {
            IslandMode::Alert
        } else if self.activities.is_empty() {
            IslandMode::Hidden
        } else if self.expanded {
            IslandMode::Expanded
        } else {
            IslandMode::Compact
        }
    }

    pub fn activities(&self) -> &[(SharedString, Activity)] {
        &self.activities
    }

    /// The window height the island needs right now, or `None` once it has
    /// shrunk away and the window can be hidden.
    pub fn window_height(&self) -> Option<Pixels> {
        self.on_screen.then(|| TOP + self.target_size().1 + SHADOW)
    }

    /// Sample data: makes the fake activities move (timers count down,
    /// downloads progress). In your app, call `show` with real values instead.
    pub fn start_sample_feed(&mut self, cx: &mut Context<Self>) {
        self._sample_feed = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update(cx, |this, cx| this.sample_tick(cx)).is_err() {
                    break;
                }
            }
        });
    }

    fn sample_tick(&mut self, cx: &mut Context<Self>) {
        let mut finished = Vec::new();
        for (id, activity) in &mut self.activities {
            match activity {
                Activity::Timer {
                    seconds_left,
                    running: true,
                } => {
                    *seconds_left = seconds_left.saturating_sub(1);
                    if *seconds_left == 0 {
                        finished.push((id.clone(), Alert::TimerDone));
                    }
                }
                Activity::Music {
                    position,
                    length,
                    playing: true,
                    ..
                } => *position = (*position + 1) % (*length).max(1),
                Activity::Download { name, percent } => {
                    *percent = (*percent + 5).min(100);
                    if *percent == 100 {
                        let name = name.clone();
                        finished.push((id.clone(), Alert::DownloadDone { name }));
                    }
                }
                Activity::Call { seconds, .. } => *seconds += 1,
                _ => {}
            }
        }
        for (id, alert) in finished {
            self.remove(&id, cx);
            self.alert(id, alert, cx);
        }
        cx.notify();
    }

    fn end_alert(&mut self, cx: &mut Context<Self>) {
        self.alert = None;
        self._alert_timer = Task::ready(());
        self.changed(cx);
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        if self.mode() != IslandMode::Hidden {
            self._hide_timer = Task::ready(());
            self.on_screen = true;
        } else if self.on_screen {
            self._hide_timer = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(HIDE_AFTER).await;
                this.update(cx, |this, cx| {
                    this.on_screen = this.mode() != IslandMode::Hidden;
                    cx.notify();
                })
                .ok();
            });
        }
        cx.notify();
    }

    /// Emits the action, then makes the change the button promises. Your app
    /// can still send its own `show`/`remove`: repeating the change is harmless.
    fn act(&mut self, action: IslandAction, cx: &mut Context<Self>) {
        if let Some((id, alert)) = self.alert.clone() {
            cx.emit(IslandEvent::Action {
                id: id.clone(),
                action,
            });
            self.end_alert(cx);
            if let (Alert::IncomingCall { name }, IslandAction::Accept) = (alert, action) {
                let call = Activity::Call {
                    name,
                    seconds: 0,
                    muted: false,
                };
                self.show(id, call, cx);
            }
            return;
        }
        let Some((id, activity)) = self.activities.get_mut(self.main) else {
            return;
        };
        let id = id.clone();
        cx.emit(IslandEvent::Action {
            id: id.clone(),
            action,
        });
        match (activity, action) {
            (Activity::Timer { running, .. }, IslandAction::PlayPause)
            | (
                Activity::Music {
                    playing: running, ..
                },
                IslandAction::PlayPause,
            ) => *running = !*running,
            (Activity::Timer { seconds_left, .. }, IslandAction::AddMinute) => *seconds_left += 60,
            (Activity::Music { position, .. }, IslandAction::Previous | IslandAction::Next) => {
                *position = 0
            }
            (Activity::Call { muted, .. }, IslandAction::Mute) => *muted = !*muted,
            (_, IslandAction::Stop | IslandAction::Cancel | IslandAction::EndCall) => {
                return self.remove(&id, cx);
            }
            _ => {}
        }
        cx.notify();
    }

    fn step_activity(&mut self, by: isize, cx: &mut Context<Self>) {
        let count = self.activities.len() as isize;
        if count > 1 {
            self.main = (self.main as isize + by).rem_euclid(count) as usize;
            cx.notify();
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let mode = self.mode();
        match event.keystroke.key.as_str() {
            // Only on the island itself: on a focused button these press the button.
            "enter" | "space" if self.focus_handle.is_focused(window) => match mode {
                IslandMode::Compact | IslandMode::Expanded => {
                    self.expanded = !self.expanded;
                    cx.notify();
                }
                _ => return,
            },
            "escape" => match mode {
                IslandMode::Expanded => {
                    self.expanded = false;
                    window.focus(&self.focus_handle, cx);
                    cx.notify();
                }
                IslandMode::Alert if self.alert_closes() => self.act(IslandAction::Dismiss, cx),
                _ => return,
            },
            "left" | "right" if mode != IslandMode::Alert => {
                self.step_activity(if event.keystroke.key == "left" { -1 } else { 1 }, cx)
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn alert_closes(&self) -> bool {
        self.alert
            .as_ref()
            .is_some_and(|(_, alert)| alert.closes_after().is_some())
    }

    /// Width, height and corner radius for the current state.
    fn target_size(&self) -> (Pixels, Pixels, Pixels) {
        match self.mode() {
            IslandMode::Hidden => self.last_size,
            IslandMode::Compact => (px(280.), px(36.), px(18.)),
            IslandMode::Alert => match self.alert {
                Some((_, Alert::IncomingCall { .. })) => (px(380.), px(64.), px(24.)),
                _ => (px(360.), px(64.), px(24.)),
            },
            IslandMode::Expanded => {
                let height = match self.activities.get(self.main) {
                    Some((_, Activity::Timer { .. })) => 150.,
                    Some((_, Activity::Music { .. })) => 148.,
                    Some((_, Activity::Download { .. })) => 138.,
                    _ => 112.,
                };
                (px(380.), px(height), px(22.))
            }
        }
    }

    fn button(
        &self,
        action: IslandAction,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new(SharedString::from(format!("{action:?}")))
            .small()
            .label(label)
            .on_click(cx.listener(move |this, _, window, cx| {
                // Not also a click on the island behind the button.
                cx.stop_propagation();
                this.act(action, cx);
                // The button may be gone now (Stop, End call): keep the keyboard on the island.
                window.focus(&this.focus_handle, cx);
            }))
    }

    fn render_content(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let (warning, success, info, primary) =
            (theme.warning, theme.success, theme.info, theme.primary);
        let sub = |text: SharedString| div().text_xs().text_color(muted).truncate().child(text);
        let title = |text: SharedString| div().font_semibold().truncate().child(text);
        let text = |lead: Div, heading: SharedString, detail: SharedString| {
            h_flex()
                .gap_2p5()
                .min_w_0()
                .child(lead)
                .child(v_flex().min_w_0().child(title(heading)).child(sub(detail)))
        };

        if let Some((_, alert)) = &self.alert {
            let (lead, heading, detail, right): (Div, SharedString, SharedString, AnyElement) =
                match alert {
                    Alert::IncomingCall { name } => (
                        avatar(name, success),
                        name.clone(),
                        "Incoming call".into(),
                        h_flex()
                            .gap_1p5()
                            .child(self.button(IslandAction::Decline, "Decline", cx).danger())
                            .child(self.button(IslandAction::Accept, "Accept", cx).success())
                            .into_any_element(),
                    ),
                    Alert::Message { from, text } => (
                        chip(Lucide::MessageSquare, info),
                        from.clone(),
                        text.clone(),
                        self.button(IslandAction::Reply, "Reply", cx)
                            .into_any_element(),
                    ),
                    Alert::Charging { percent } => (
                        chip(Lucide::BatteryCharging, success),
                        "Charging".into(),
                        format!("Battery at {percent}%").into(),
                        value(format!("{percent}%"), success),
                    ),
                    Alert::DownloadDone { name } => (
                        chip(Lucide::Download, info),
                        "Download finished".into(),
                        name.clone(),
                        self.button(IslandAction::Open, "Open", cx)
                            .into_any_element(),
                    ),
                    Alert::TimerDone => (
                        chip(Lucide::Timer, warning),
                        "Timer done".into(),
                        "Time's up".into(),
                        self.button(IslandAction::Dismiss, "Dismiss", cx)
                            .into_any_element(),
                    ),
                };
            return h_flex()
                .h(px(62.))
                .px_3()
                .gap_2()
                .child(text(lead, heading, detail))
                .child(div().ml_auto().flex_none().child(right))
                .into_any_element();
        }

        let Some((_, activity)) = self.activities.get(self.main) else {
            return div().into_any_element();
        };

        if !self.expanded {
            let (icon, color, label, right): (Lucide, Hsla, SharedString, AnyElement) =
                match activity {
                    Activity::Timer { seconds_left, .. } => (
                        Lucide::Timer,
                        warning,
                        "Timer".into(),
                        value(clock(*seconds_left), warning),
                    ),
                    Activity::Music {
                        title,
                        position,
                        playing,
                        ..
                    } => (
                        Lucide::Music,
                        primary,
                        title.clone(),
                        bars(*position, *playing, primary).into_any_element(),
                    ),
                    Activity::Download { name, percent } => (
                        Lucide::Download,
                        info,
                        name.clone(),
                        value(format!("{percent}%"), info),
                    ),
                    Activity::Call { name, seconds, .. } => (
                        Lucide::Phone,
                        success,
                        name.clone(),
                        value(clock(*seconds), success),
                    ),
                };
            return h_flex()
                .h(px(34.))
                .px(px(6.))
                .gap_2()
                .child(chip(icon, color))
                .child(title(label))
                .child(div().ml_auto().pr_1().flex_none().child(right))
                .into_any_element();
        }

        let card = v_flex().p_3().gap_2p5();
        let buttons = || h_flex().gap_1p5();
        match activity {
            Activity::Timer {
                seconds_left,
                running,
            } => card
                .child(text(
                    chip(Lucide::Timer, warning),
                    "Timer".into(),
                    if *running { "Running" } else { "Paused" }.into(),
                ))
                .child(
                    div()
                        .text_3xl()
                        .font_semibold()
                        .line_height(px(32.))
                        .child(clock(*seconds_left)),
                )
                .child(
                    buttons()
                        .child(self.button(
                            IslandAction::PlayPause,
                            if *running { "Pause" } else { "Resume" },
                            cx,
                        ))
                        .child(self.button(IslandAction::AddMinute, "+1 min", cx))
                        .child(self.button(IslandAction::Stop, "Stop", cx).danger()),
                ),
            Activity::Music {
                title: track,
                artist,
                position,
                length,
                playing,
            } => card
                .child(
                    h_flex()
                        .child(text(
                            chip(Lucide::Music, primary).size(px(34.)),
                            track.clone(),
                            artist.clone(),
                        ))
                        .child(div().ml_auto().child(bars(*position, *playing, primary))),
                )
                .child(
                    v_flex()
                        .gap_1()
                        .child(progress(
                            *position as f32 / (*length).max(1) as f32,
                            primary,
                        ))
                        .child(
                            h_flex()
                                .justify_between()
                                .text_xs()
                                .text_color(muted)
                                .child(clock(*position))
                                .child(clock(*length)),
                        ),
                )
                .child(
                    buttons()
                        .child(
                            self.button(IslandAction::Previous, "Previous", cx)
                                .icon(Icon::new(Lucide::SkipBack)),
                        )
                        .child(
                            self.button(
                                IslandAction::PlayPause,
                                if *playing { "Pause" } else { "Play" },
                                cx,
                            )
                            .icon(Icon::new(if *playing {
                                Lucide::Pause
                            } else {
                                Lucide::Play
                            })),
                        )
                        .child(
                            self.button(IslandAction::Next, "Next", cx)
                                .icon(Icon::new(Lucide::SkipForward)),
                        ),
                ),
            Activity::Download { name, percent } => card
                .child(text(
                    chip(Lucide::Download, info),
                    name.clone(),
                    // Sample estimate: your app knows the real time left.
                    format!("{percent}% · {} s left", (100 - percent).div_ceil(5)).into(),
                ))
                .child(progress(*percent as f32 / 100., info))
                .child(
                    buttons()
                        .child(self.button(IslandAction::Cancel, "Cancel", cx))
                        .child(self.button(IslandAction::ShowInFolder, "Show in folder", cx)),
                ),
            Activity::Call {
                name,
                seconds,
                muted: is_muted,
            } => card
                .child(text(
                    avatar(name, success),
                    name.clone(),
                    format!(
                        "On call · {}{}",
                        clock(*seconds),
                        if *is_muted { " · muted" } else { "" }
                    )
                    .into(),
                ))
                .child(
                    buttons()
                        .child(
                            self.button(
                                IslandAction::Mute,
                                if *is_muted { "Unmute" } else { "Mute" },
                                cx,
                            )
                            .icon(Icon::new(if *is_muted {
                                Lucide::MicOff
                            } else {
                                Lucide::Mic
                            })),
                        )
                        .child(self.button(IslandAction::EndCall, "End call", cx).danger()),
                ),
        }
        .into_any_element()
    }
}

fn clock(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn badge(color: Hsla) -> Div {
    div()
        .size(px(24.))
        .flex_none()
        .rounded(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .text_color(color)
        .bg(color.opacity(0.16))
}

fn chip(icon: Lucide, color: Hsla) -> Div {
    badge(color).child(Icon::new(icon).small())
}

fn avatar(name: &str, color: Hsla) -> Div {
    let initials: String = name
        .split_whitespace()
        .filter_map(|word| word.chars().next())
        .take(2)
        .collect();
    badge(color)
        .size(px(34.))
        .rounded_full()
        .text_xs()
        .font_semibold()
        .child(initials)
}

fn value(text: impl Into<SharedString>, color: Hsla) -> AnyElement {
    div()
        .font_semibold()
        .text_color(color)
        .child(text.into())
        .into_any_element()
}

/// Small equaliser bars; flat while paused.
fn bars(position: u32, playing: bool, color: Hsla) -> Div {
    h_flex()
        .items_end()
        .gap(px(2.))
        .h(px(14.))
        .children((0..4).map(move |i| {
            let height = if playing {
                4. + ((position * 7 + i * 5) % 11) as f32
            } else {
                3.
            };
            div().w(px(3.)).h(px(height)).rounded(px(1.)).bg(color)
        }))
}

fn progress(fraction: f32, color: Hsla) -> Div {
    div()
        .h(px(4.))
        .w_full()
        .rounded_full()
        .bg(color.opacity(0.2))
        .child(
            div()
                .h_full()
                .rounded_full()
                .bg(color)
                .w(relative(fraction.clamp(0., 1.))),
        )
}

impl Render for FloatingIsland {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.on_screen {
            return div().into_any_element();
        }
        let mode = self.mode();
        let hiding = mode == IslandMode::Hidden;
        let (width, height, radius) = if hiding {
            // Shrink towards a small pill while fading out.
            (px(120.), px(24.), px(12.))
        } else {
            self.last_size = self.target_size();
            self.last_size
        };

        // A new id replays the content fade when the state or activity changes.
        let main_id = match &self.alert {
            Some((id, _)) => id.clone(),
            None => self
                .activities
                .get(self.main)
                .map(|(id, _)| id.clone())
                .unwrap_or_default(),
        };
        if self.content_key != (mode, main_id.clone()) {
            self.content_key = (mode, main_id);
            self.content_count += 1;
        }
        let content = div()
            .size_full()
            .child(if hiding {
                div().into_any_element()
            } else {
                self.render_content(cx)
            })
            .with_animation(
                ("content", self.content_count),
                Animation::new(Duration::from_millis(260)),
                |this, t| this.opacity(t),
            );

        let theme = cx.theme();
        let (popover, border, foreground, font) = (
            theme.popover,
            theme.border,
            theme.foreground,
            theme.font_family.clone(),
        );
        let second = (mode == IslandMode::Compact && self.activities.len() > 1).then(|| match self
            .activities[(self.main + 1) % self.activities.len()]
        .1
        {
            Activity::Timer { .. } => (Lucide::Timer, theme.warning),
            Activity::Music { .. } => (Lucide::Music, theme.primary),
            Activity::Download { .. } => (Lucide::Download, theme.info),
            Activity::Call { .. } => (Lucide::Phone, theme.success),
        });
        // The next activity, as a bubble beside the pill: click it to switch.
        let bubble = second.map(|(icon, color)| {
            div()
                .id("next-activity")
                .size(px(36.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(popover)
                .border_1()
                .border_color(border)
                .shadow_lg()
                .text_color(color)
                .child(Icon::new(icon).small())
                .on_click(cx.listener(|this, _, _, cx| this.step_activity(1, cx)))
        });

        let spring =
            |target: Pixels, from: Pixels| SpringAnimation::new(SPRING).to(target).from(from);
        let island = div()
            .with_spring("island-width", spring(width, px(60.)), |this, w| this.w(w))
            .child(
                div()
                    .id("island")
                    // Lets tests find it; does nothing in a normal build.
                    .test_support()
                    .role(Role::Button)
                    .aria_label("Activity")
                    .aria_expanded(mode == IslandMode::Expanded)
                    .track_focus(&self.focus_handle)
                    .on_key_down(
                        cx.listener(|this, event, window, cx| this.on_key(event, window, cx)),
                    )
                    .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                        // GPUI also "clicks" a focused element on Enter/Space; on_key handles those.
                        if matches!(event, ClickEvent::Keyboard(_)) {
                            return;
                        }
                        window.focus(&this.focus_handle, cx);
                        match this.mode() {
                            IslandMode::Compact => {
                                this.expanded = true;
                                cx.notify();
                            }
                            IslandMode::Alert if this.alert_closes() => {
                                this.act(IslandAction::Dismiss, cx)
                            }
                            _ => {}
                        }
                    }))
                    .w_full()
                    .overflow_hidden()
                    .bg(popover)
                    .border_1()
                    .border_color(border)
                    .rounded(radius)
                    .shadow_lg()
                    .child(content)
                    .with_spring("island-height", spring(height, px(16.)), |this, h| {
                        this.h(h)
                    }),
            );

        // The window is transparent: only the island is drawn.
        let root = h_flex()
            .size_full()
            .items_start()
            .justify_center()
            .gap_2()
            .pt(TOP)
            .font_family(font)
            .text_sm()
            .text_color(foreground)
            .child(island)
            .children(bubble);
        if hiding {
            root.with_animation("hide", Animation::new(HIDE_AFTER), |this, t| {
                this.opacity(1. - t)
            })
            .into_any_element()
        } else {
            root.into_any_element()
        }
    }
}
