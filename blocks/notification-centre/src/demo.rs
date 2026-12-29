//! Demo content for the window: buttons that send sample notifications.
//! You don't need this file; put your own view in with `set_content`.

use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    v_flex,
};
use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, SharedString, Styled as _, WeakEntity,
    Window, div,
};

use crate::{Item, NotificationCentre};

const SAMPLES: [(&str, &str, &str, &str); 3] = [
    (
        "Builds",
        "Build #142 failed",
        "1 test failed in lexer::tests::unicode.",
        "View log",
    ),
    (
        "Chat",
        "Alex mentioned you in #dev",
        "\"Can you check the island animation on Linux?\"",
        "Reply",
    ),
    (
        "Updates",
        "Version 2.4.1 is ready",
        "Fixes a crash when opening large folders.",
        "Restart",
    ),
];

pub struct DemoApp {
    centre: WeakEntity<NotificationCentre>,
    sent: usize,
}

impl DemoApp {
    pub fn new(centre: WeakEntity<NotificationCentre>) -> Self {
        Self { centre, sent: 0 }
    }
}

impl Render for DemoApp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .p_6()
            .gap_3()
            .max_w(gpui_kit::px(320.))
            .child(
                div()
                    .text_color(muted)
                    .child("Your app goes here. Try the panel with Alt+N, or send one:"),
            )
            .children(
                SAMPLES
                    .iter()
                    .enumerate()
                    .map(|(ix, (app, title, body, action))| {
                        Button::new(("send", ix))
                            .outline()
                            .small()
                            .label(format!("New: {title}"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.sent += 1;
                                let item = Item::new(
                                    SharedString::from(format!("demo-{}", this.sent)),
                                    *app,
                                    *title,
                                )
                                .body(*body)
                                .action(*action);
                                _ = this
                                    .centre
                                    .update(cx, |centre, cx| centre.push(item, window, cx));
                            }))
                    }),
            )
            .child(
                Button::new("wake")
                    .ghost()
                    .small()
                    .label("Bring snoozed back now")
                    .on_click(cx.listener(|this, _, _, cx| {
                        _ = this.centre.update(cx, |centre, cx| {
                            let ids: Vec<_> =
                                centre.snoozed().map(|item| item.id.clone()).collect();
                            for id in ids {
                                centre.unsnooze(&id, cx);
                            }
                        });
                    })),
            )
    }
}
