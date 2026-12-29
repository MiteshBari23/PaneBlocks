//! Demo controls for the floating island: each button sends the island an
//! event, the way your app would. Used by `main.rs` and the browser preview.
//! You don't need this file in your app.

use gpui_kit::component::{
    ActiveTheme as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Window, div,
};

use crate::{Activity, Alert, FloatingIsland};

type Demo = fn(&mut FloatingIsland, &mut Context<FloatingIsland>);

/// Each entry is something your app would send to the island.
pub const DEMOS: [(&str, Demo); 7] = [
    ("Timer 30 s", |island, cx| {
        let timer = Activity::Timer {
            seconds_left: 30,
            running: true,
        };
        island.show("tea", timer, cx)
    }),
    ("Music", |island, cx| {
        let music = Activity::Music {
            title: "Night Drive".into(),
            artist: "Sample Artist".into(),
            position: 0,
            length: 214,
            playing: true,
        };
        island.show("player", music, cx)
    }),
    ("Download", |island, cx| {
        let download = Activity::Download {
            name: "design-assets.zip".into(),
            percent: 0,
        };
        island.show("assets", download, cx)
    }),
    ("Incoming call", |island, cx| {
        let call = Alert::IncomingCall {
            name: "Alex Kim".into(),
        };
        island.alert("call-1", call, cx)
    }),
    ("Message", |island, cx| {
        let message = Alert::Message {
            from: "Sam".into(),
            text: "Lunch at one?".into(),
        };
        island.alert("msg-1", message, cx)
    }),
    ("Charging", |island, cx| {
        island.alert("battery", Alert::Charging { percent: 80 }, cx)
    }),
    ("Clear all", |island, cx| island.clear(cx)),
];

pub struct DemoControls {
    pub island: Entity<FloatingIsland>,
}

impl Render for DemoControls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let hint = |keys: &'static str, action: &'static str| {
            h_flex()
                .gap_2()
                .child(div().w(gpui_kit::px(96.)).font_semibold().child(keys))
                .child(div().text_color(muted).child(action))
        };
        v_flex()
            .p_4()
            .gap_3()
            .child(div().font_semibold().child("Floating island demo"))
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child("Each button is an event from your app."),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .children(DEMOS.iter().enumerate().map(|(i, &(label, run))| {
                        let island = self.island.clone();
                        Button::new(i)
                            .label(label)
                            .when(label == "Clear all", |button| button.danger())
                            .on_click(move |_, _, cx| island.update(cx, run))
                    })),
            )
            .child(
                v_flex()
                    .gap_1()
                    .text_sm()
                    .child(hint("Click", "Open the card; dismiss an alert"))
                    .child(hint("Enter, Space", "Open or close the card"))
                    .child(hint("Esc", "Close the card or dismiss an alert"))
                    .child(hint("← →", "Switch between activities"))
                    .child(hint("Tab", "Move between the card's buttons")),
            )
    }
}
