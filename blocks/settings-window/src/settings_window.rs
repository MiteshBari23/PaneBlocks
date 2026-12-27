//! Settings window: title bar, collapsible sidebar and four settings pages.
//!
//! Copy this file into your project, then:
//!
//! 1. Call [`init`] once, after `gpui_kit::init(cx)`, to bind the shortcuts.
//! 2. Open a window with `TitleBar::window_options()` and [`SettingsWindow::new`].
//! 3. Replace the sample [`AppSettings`] with your own, and subscribe to
//!    [`SettingsEvent`] to save changes.
//!
//! The block does no I/O. It applies the theme and text size to the app, and
//! reports every change as an event.

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, IndexPath, Theme, ThemeMode, TitleBar,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    kbd::Kbd,
    radio::RadioGroup,
    scroll::ScrollableElement as _,
    select::{Select, SelectEvent, SelectState},
    sidebar::{Sidebar, SidebarGroup, SidebarMenu, SidebarMenuItem, SidebarToggleButton},
    switch::Switch,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement as _, IntoElement, KeyBinding, MouseButton, ParentElement as _,
    Render, SharedString, Styled as _, Subscription, Window, actions, div, px,
};

const KEY_CONTEXT: &str = "SettingsWindow";

/// Below this window width the sidebar always shows icons only.
const COMPACT_WIDTH: f32 = 680.;

const LANGUAGES: [&str; 5] = ["English", "Deutsch", "Español", "Français", "Português"];

actions!(
    settings_window,
    [
        ToggleSidebar,
        ShowGeneral,
        ShowAppearance,
        ShowNotifications,
        ShowAccount
    ]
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

/// Bind the block's keyboard shortcuts.
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(shortcut!("b"), ToggleSidebar, Some(KEY_CONTEXT)),
        KeyBinding::new(shortcut!("1"), ShowGeneral, Some(KEY_CONTEXT)),
        KeyBinding::new(shortcut!("2"), ShowAppearance, Some(KEY_CONTEXT)),
        KeyBinding::new(shortcut!("3"), ShowNotifications, Some(KEY_CONTEXT)),
        KeyBinding::new(shortcut!("4"), ShowAccount, Some(KEY_CONTEXT)),
    ]);
}

// ---------------------------------------------------------------------------
// Data: replace with your own settings.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    System,
    Light,
    Dark,
}

impl Appearance {
    const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextSize {
    Small,
    Medium,
    Large,
}

impl TextSize {
    const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    fn label(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
        }
    }

    /// The base font size. All spacing and controls scale with it.
    fn pixels(self) -> f32 {
        match self {
            Self::Small => 14.,
            Self::Medium => 16.,
            Self::Large => 18.,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppSettings {
    pub launch_at_login: bool,
    pub restore_windows: bool,
    pub automatic_updates: bool,
    pub language: SharedString,
    pub appearance: Appearance,
    pub text_size: TextSize,
    pub notifications: bool,
    pub notification_sound: bool,
    pub weekly_summary: bool,
    pub display_name: SharedString,
    pub email: SharedString,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            launch_at_login: false,
            restore_windows: true,
            automatic_updates: true,
            language: LANGUAGES[0].into(),
            appearance: Appearance::System,
            text_size: TextSize::Medium,
            notifications: true,
            notification_sound: true,
            weekly_summary: false,
            display_name: "Sam Rivera".into(),
            email: "sam@example.com".into(),
        }
    }
}

pub enum SettingsEvent {
    /// A setting changed. Save the new values here.
    Changed(AppSettings),
}

// ---------------------------------------------------------------------------
// View
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Appearance,
    Notifications,
    Account,
}

impl Page {
    const ALL: [Self; 4] = [
        Self::General,
        Self::Appearance,
        Self::Notifications,
        Self::Account,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Notifications => "Notifications",
            Self::Account => "Account",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::General => "Startup, updates and language.",
            Self::Appearance => "Theme and text size.",
            Self::Notifications => "What the app tells you about, and how.",
            Self::Account => "Your name and email address.",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::General => IconName::Settings,
            Self::Appearance => IconName::Palette,
            Self::Notifications => IconName::Bell,
            Self::Account => IconName::CircleUser,
        }
    }
}

pub struct SettingsWindow {
    settings: AppSettings,
    page: Page,
    sidebar_collapsed: bool,
    focus_handle: FocusHandle,
    content_focus: FocusHandle,
    language: Entity<SelectState<Vec<SharedString>>>,
    display_name: Entity<InputState>,
    email: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SettingsEvent> for SettingsWindow {}

impl Focusable for SettingsWindow {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl SettingsWindow {
    pub fn new(settings: AppSettings, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let languages: Vec<SharedString> = LANGUAGES.into_iter().map(Into::into).collect();
        let selected = languages
            .iter()
            .position(|language| *language == settings.language)
            .map(|row| IndexPath::default().row(row));
        let language = cx.new(|cx| SelectState::new(languages, selected, window, cx));
        let display_name =
            cx.new(|cx| InputState::new(window, cx).default_value(settings.display_name.clone()));
        let email = cx.new(|cx| InputState::new(window, cx).default_value(settings.email.clone()));

        let subscriptions = vec![
            cx.subscribe(
                &language,
                |this, _, event: &SelectEvent<Vec<SharedString>>, cx| {
                    let SelectEvent::Confirm(value) = event;
                    if let Some(value) = value.clone() {
                        this.change(cx, |settings| settings.language = value);
                    }
                },
            ),
            cx.subscribe_in(&display_name, window, Self::on_account_input),
            cx.subscribe_in(&email, window, Self::on_account_input),
            // Follow the operating system while the theme is set to "System".
            cx.observe_window_appearance(window, |this, window, cx| {
                this.apply_appearance(window, cx);
            }),
        ];

        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);

        let this = Self {
            settings,
            page: Page::General,
            sidebar_collapsed: false,
            focus_handle,
            content_focus: cx.focus_handle(),
            language,
            display_name,
            email,
            _subscriptions: subscriptions,
        };
        this.apply_appearance(window, cx);
        this
    }

    pub fn settings(&self) -> &AppSettings {
        &self.settings
    }

    pub fn page(&self) -> Page {
        self.page
    }

    pub fn is_sidebar_collapsed(&self) -> bool {
        self.sidebar_collapsed
    }

    pub fn show_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        // A focused field disappears with its page. Keep focus in the window,
        // or the keyboard shortcuts stop working.
        if self.content_focus.contains_focused(window, cx) {
            window.focus(&self.focus_handle, cx);
        }
        self.page = page;
        cx.notify();
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        cx.notify();
    }

    /// Every edit goes through here, so there is one place that reports changes.
    fn change(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut AppSettings)) {
        let before = self.settings.clone();
        edit(&mut self.settings);
        if self.settings != before {
            cx.emit(SettingsEvent::Changed(self.settings.clone()));
            cx.notify();
        }
    }

    fn apply_appearance(&self, window: &mut Window, cx: &mut App) {
        match self.settings.appearance {
            Appearance::System => Theme::sync_system_appearance(Some(window), cx),
            Appearance::Light => Theme::change(ThemeMode::Light, Some(window), cx),
            Appearance::Dark => Theme::change(ThemeMode::Dark, Some(window), cx),
        }
        // Loading a theme resets the font size, so set it afterwards.
        let font_size = px(self.settings.text_size.pixels());
        Theme::update(cx, |theme| theme.font_size = font_size);
    }

    fn on_account_input(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } => self.save_account(cx),
            _ => {}
        }
    }

    fn account_draft(&self, cx: &App) -> (SharedString, SharedString) {
        let trimmed = |input: &Entity<InputState>| -> SharedString {
            input.read(cx).value().trim().to_string().into()
        };
        (trimmed(&self.display_name), trimmed(&self.email))
    }

    fn can_save_account(&self, cx: &App) -> bool {
        let (name, email) = self.account_draft(cx);
        let changed = name != self.settings.display_name || email != self.settings.email;
        changed && !name.is_empty() && looks_like_email(&email)
    }

    fn save_account(&mut self, cx: &mut Context<Self>) {
        if self.can_save_account(cx) {
            let (name, email) = self.account_draft(cx);
            self.change(cx, |settings| {
                settings.display_name = name;
                settings.email = email;
            });
        }
    }

    // -- Window chrome ------------------------------------------------------

    fn render_title_bar(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        TitleBar::new().child(
            h_flex()
                .gap_2()
                .when(!compact, |this| {
                    this.child(
                        // Stop the title bar from starting a window drag here.
                        div()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(
                                SidebarToggleButton::new()
                                    .accessibility_label("Toggle sidebar")
                                    .collapsed(self.sidebar_collapsed)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_sidebar(cx);
                                    })),
                            ),
                    )
                })
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child("Settings"),
                ),
        )
    }

    fn render_sidebar(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let items = Page::ALL.map(|page| {
            SidebarMenuItem::new(page.title())
                .icon(page.icon())
                .active(self.page == page)
                .on_click(cx.listener(move |this, _, window, cx| this.show_page(page, window, cx)))
        });

        Sidebar::new("settings-sidebar")
            .w(px(220.))
            .collapsed(compact || self.sidebar_collapsed)
            .child(SidebarGroup::new("Settings").child(SidebarMenu::new().children(items)))
    }

    // -- Pages --------------------------------------------------------------

    fn render_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        match self.page {
            Page::General => self.render_general(window, cx),
            Page::Appearance => self.render_appearance(cx),
            Page::Notifications => self.render_notifications(cx),
            Page::Account => self.render_account(cx),
        }
    }

    fn render_general(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let settings = &self.settings;
        v_flex()
            .gap_6()
            .child(section(
                "Startup",
                [
                    row(
                        "Open at login",
                        "Start the app when you sign in to your computer.",
                        self.switch(
                            "launch-at-login",
                            "Open at login",
                            settings.launch_at_login,
                            |settings, on| settings.launch_at_login = on,
                            cx,
                        ),
                        cx,
                    ),
                    row(
                        "Restore windows",
                        "Reopen the windows from your last session.",
                        self.switch(
                            "restore-windows",
                            "Restore windows",
                            settings.restore_windows,
                            |settings, on| settings.restore_windows = on,
                            cx,
                        ),
                        cx,
                    ),
                    row(
                        "Automatic updates",
                        "Download updates and install them on restart.",
                        self.switch(
                            "automatic-updates",
                            "Automatic updates",
                            settings.automatic_updates,
                            |settings, on| settings.automatic_updates = on,
                            cx,
                        ),
                        cx,
                    ),
                ],
                cx,
            ))
            .child(section(
                "Language",
                [row(
                    "Display language",
                    "Used for menus, buttons and messages.",
                    div().w_40().child(
                        Select::new(&self.language)
                            .id("language")
                            .accessibility_label("Display language"),
                    ),
                    cx,
                )],
                cx,
            ))
            .child(section(
                "Keyboard shortcuts",
                [
                    row(
                        "Switch page",
                        "Go to General, Appearance, Notifications or Account.",
                        h_flex()
                            .gap_1()
                            .children(Kbd::binding_for_action(
                                &ShowGeneral,
                                Some(KEY_CONTEXT),
                                window,
                            ))
                            .child("–")
                            .children(Kbd::binding_for_action(
                                &ShowAccount,
                                Some(KEY_CONTEXT),
                                window,
                            )),
                        cx,
                    ),
                    row(
                        "Toggle sidebar",
                        "Show labels, or icons only.",
                        h_flex().children(Kbd::binding_for_action(
                            &ToggleSidebar,
                            Some(KEY_CONTEXT),
                            window,
                        )),
                        cx,
                    ),
                ],
                cx,
            ))
            .into_any_element()
    }

    fn render_appearance(&self, cx: &mut Context<Self>) -> AnyElement {
        let settings = &self.settings;
        section(
            "Display",
            [
                row(
                    "Theme",
                    "System follows your computer's light or dark mode.",
                    RadioGroup::horizontal("appearance")
                        .children(Appearance::ALL.map(Appearance::label))
                        .selected_index(
                            Appearance::ALL
                                .iter()
                                .position(|a| *a == settings.appearance),
                        )
                        .on_change(cx.listener(|this, ix: &usize, window, cx| {
                            let appearance = Appearance::ALL[*ix];
                            this.change(cx, |settings| settings.appearance = appearance);
                            this.apply_appearance(window, cx);
                        })),
                    cx,
                ),
                row(
                    "Text size",
                    "Scales text, controls and spacing together.",
                    RadioGroup::horizontal("text-size")
                        .children(TextSize::ALL.map(TextSize::label))
                        .selected_index(TextSize::ALL.iter().position(|s| *s == settings.text_size))
                        .on_change(cx.listener(|this, ix: &usize, window, cx| {
                            let text_size = TextSize::ALL[*ix];
                            this.change(cx, |settings| settings.text_size = text_size);
                            this.apply_appearance(window, cx);
                        })),
                    cx,
                ),
            ],
            cx,
        )
        .into_any_element()
    }

    fn render_notifications(&self, cx: &mut Context<Self>) -> AnyElement {
        let settings = &self.settings;
        // These depend on the main switch, so they are disabled with it.
        let disabled = !settings.notifications;
        section(
            "Desktop notifications",
            [
                row(
                    "Allow notifications",
                    "Show messages from this app on your desktop.",
                    self.switch(
                        "notifications",
                        "Allow notifications",
                        settings.notifications,
                        |settings, on| settings.notifications = on,
                        cx,
                    ),
                    cx,
                ),
                row(
                    "Play a sound",
                    "Play a short sound with each notification.",
                    self.switch(
                        "notification-sound",
                        "Play a sound",
                        settings.notification_sound,
                        |settings, on| settings.notification_sound = on,
                        cx,
                    )
                    .disabled(disabled),
                    cx,
                ),
                row(
                    "Weekly summary",
                    "Get one notification each Monday with last week's activity.",
                    self.switch(
                        "weekly-summary",
                        "Weekly summary",
                        settings.weekly_summary,
                        |settings, on| settings.weekly_summary = on,
                        cx,
                    )
                    .disabled(disabled),
                    cx,
                ),
            ],
            cx,
        )
        .into_any_element()
    }

    fn render_account(&self, cx: &mut Context<Self>) -> AnyElement {
        let (name, email) = self.account_draft(cx);
        let error = if name.is_empty() {
            Some("Enter a display name.")
        } else if !looks_like_email(&email) {
            Some("Enter an email address like name@example.com.")
        } else {
            None
        };

        v_flex()
            .gap_4()
            .child(section(
                "Profile",
                [
                    row(
                        "Display name",
                        "Shown to people you share with.",
                        div().w_56().child(
                            Input::new(&self.display_name)
                                .id("display-name")
                                .aria_label("Display name"),
                        ),
                        cx,
                    ),
                    row(
                        "Email",
                        "Used for sign-in and receipts.",
                        div()
                            .w_56()
                            .child(Input::new(&self.email).id("email").aria_label("Email")),
                        cx,
                    ),
                ],
                cx,
            ))
            .child(
                h_flex()
                    .justify_end()
                    .gap_3()
                    .when_some(error, |this, error| {
                        this.child(div().text_sm().text_color(cx.theme().danger).child(error))
                    })
                    .child(
                        Button::new("save-account")
                            .primary()
                            .label("Save changes")
                            .disabled(!self.can_save_account(cx))
                            .on_click(cx.listener(|this, _, _, cx| this.save_account(cx))),
                    ),
            )
            .into_any_element()
    }

    fn switch(
        &self,
        id: &'static str,
        label: &'static str,
        checked: bool,
        set: fn(&mut AppSettings, bool),
        cx: &mut Context<Self>,
    ) -> Switch {
        Switch::new(id)
            .accessibility_label(label)
            .checked(checked)
            .on_change(cx.listener(move |this, on: &bool, _, cx| {
                let on = *on;
                this.change(cx, |settings| set(settings, on));
            }))
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compact = window.viewport_size().width < px(COMPACT_WIDTH);

        v_flex()
            .id("settings-window")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| this.toggle_sidebar(cx)))
            .on_action(cx.listener(|this, _: &ShowGeneral, window, cx| {
                this.show_page(Page::General, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowAppearance, window, cx| {
                this.show_page(Page::Appearance, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowNotifications, window, cx| {
                this.show_page(Page::Notifications, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowAccount, window, cx| {
                this.show_page(Page::Account, window, cx);
            }))
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_title_bar(compact, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .child(self.render_sidebar(compact, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .track_focus(&self.content_focus)
                            .child(
                                // Keyed by page, so each page keeps its own scroll position.
                                v_flex()
                                    .id(self.page.title())
                                    .size_full()
                                    .overflow_y_scrollbar()
                                    .child(
                                        v_flex()
                                            .w_full()
                                            .max_w(px(760.))
                                            .mx_auto()
                                            .p_6()
                                            .gap_6()
                                            .child(
                                                v_flex()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xl()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .child(self.page.title()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child(self.page.description()),
                                                    ),
                                            )
                                            .child(self.render_page(window, cx)),
                                    ),
                            ),
                    ),
            )
    }
}

// ---------------------------------------------------------------------------
// Layout helpers
// ---------------------------------------------------------------------------

/// A titled group of rows with a border and a line between rows.
fn section(
    title: &'static str,
    rows: impl IntoIterator<Item = AnyElement>,
    cx: &App,
) -> impl IntoElement {
    let border = cx.theme().border;
    v_flex()
        .gap_2()
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title))
        .child(
            v_flex()
                .border_1()
                .border_color(border)
                .rounded(cx.theme().radius_lg)
                .children(rows.into_iter().enumerate().map(|(ix, row)| {
                    div()
                        .when(ix > 0, |this| this.border_t_1().border_color(border))
                        .child(row)
                })),
        )
}

/// One setting: title and description on the left, its control on the right.
/// The control moves below the text when they do not fit side by side.
fn row(
    title: &'static str,
    description: &'static str,
    control: impl IntoElement,
    cx: &App,
) -> AnyElement {
    h_flex()
        .flex_wrap()
        .justify_between()
        .gap_x_6()
        .gap_y_2()
        .px_4()
        .py_3()
        .child(
            v_flex()
                .flex_1()
                .min_w_48()
                .gap_1()
                .child(div().text_sm().child(title))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(description),
                ),
        )
        .child(div().flex_shrink_0().child(control))
        .into_any_element()
}

/// A light check for obvious typos. Confirm the address on your server.
fn looks_like_email(email: &str) -> bool {
    email.split_once('@').is_some_and(|(name, domain)| {
        !name.is_empty()
            && !domain.contains('@')
            && !email.contains(char::is_whitespace)
            && domain
                .split_once('.')
                .is_some_and(|(host, tld)| !host.is_empty() && !tld.is_empty())
    })
}

#[cfg(test)]
mod tests {
    use super::looks_like_email;

    #[test]
    fn checks_email_shape() {
        for valid in ["a@b.co", "first.last@mail.example.com"] {
            assert!(looks_like_email(valid), "{valid}");
        }
        for invalid in [
            "", "a", "a@", "@b.co", "a@b", "a@b.", "a@.co", "a b@c.co", "a@b@c.co",
        ] {
            assert!(!looks_like_email(invalid), "{invalid}");
        }
    }
}
