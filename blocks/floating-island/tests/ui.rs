use std::{cell::RefCell, rc::Rc, time::Duration};

use floating_island::{Activity, Alert, FloatingIsland, IslandAction, IslandEvent, IslandMode};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, Entity, Focusable as _, TestAppContext,
    Window, WindowBounds, WindowOptions, px, size,
};

struct Harness {
    window: AnyWindowHandle,
    island: Entity<FloatingIsland>,
    events: Rc<RefCell<Vec<IslandEvent>>>,
}

impl Harness {
    async fn open(cx: &mut TestAppContext) -> Self {
        let events = Rc::new(RefCell::new(Vec::new()));
        let sink = events.clone();
        let (window, island) = cx
            .update(|cx| {
                gpui_kit::init(cx);
                let bounds = Bounds::new(Default::default(), size(px(420.), px(220.)));
                let options = WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                };
                gpui_kit::open_window(options, cx, move |window, cx| {
                    let island = cx.new(|cx| FloatingIsland::new(window, cx));
                    cx.subscribe(&island, move |_, event: &IslandEvent, _| {
                        sink.borrow_mut().push(event.clone());
                    })
                    .detach();
                    island
                })
            })
            .await
            .expect("open window");
        let harness = Self {
            window,
            island,
            events,
        };
        harness.step(cx, |_, _| {});
        harness
    }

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

    fn update(
        &self,
        cx: &mut TestAppContext,
        f: impl FnOnce(&mut FloatingIsland, &mut Context<FloatingIsland>),
    ) {
        let island = self.island.clone();
        self.step(cx, move |_, cx| island.update(cx, f));
    }

    fn press(&self, cx: &mut TestAppContext, key: &str) {
        self.step(cx, |window, cx| window.press(key, cx));
    }

    /// Lets the springs and fades finish first, so the target is fully drawn.
    fn click(&self, cx: &mut TestAppContext, id: &'static str) {
        cx.executor().advance_clock(Duration::from_secs(1));
        self.step(cx, |window, _| window.refresh());
        self.step(cx, |window, cx| window.click(id, cx));
    }

    fn mode(&self, cx: &mut TestAppContext) -> IslandMode {
        cx.read(|cx| self.island.read(cx).mode())
    }

    fn window_height(&self, cx: &mut TestAppContext) -> Option<f32> {
        cx.read(|cx| self.island.read(cx).window_height().map(|h| h.as_f32()))
    }

    fn action(id: &str, action: IslandAction) -> IslandEvent {
        IslandEvent::Action {
            id: id.into(),
            action,
        }
    }
}

fn timer() -> Activity {
    Activity::Timer {
        seconds_left: 30,
        running: true,
    }
}

#[gpui_kit::test]
async fn hidden_until_shown_and_gone_after_clear(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    assert_eq!(app.mode(cx), IslandMode::Hidden);
    assert_eq!(app.window_height(cx), None, "nothing on screen at start");

    app.update(cx, |island, cx| island.show("tea", timer(), cx));
    assert_eq!(app.mode(cx), IslandMode::Compact);
    assert!(app.window_height(cx).is_some());

    app.update(cx, |island, cx| island.clear(cx));
    assert_eq!(app.mode(cx), IslandMode::Hidden);
    assert!(
        app.window_height(cx).is_some(),
        "still on screen while it shrinks away"
    );
    cx.executor().advance_clock(Duration::from_millis(400));
    app.step(cx, |_, _| {});
    assert_eq!(app.window_height(cx), None);
}

#[gpui_kit::test]
async fn click_opens_and_enter_closes_without_reopening(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.update(cx, |island, cx| island.show("tea", timer(), cx));

    app.click(cx, "island");
    assert_eq!(app.mode(cx), IslandMode::Expanded);
    // Enter is also a "click" in GPUI: it must not open the card straight back up.
    app.press(cx, "enter");
    assert_eq!(app.mode(cx), IslandMode::Compact);
    app.press(cx, "space");
    assert_eq!(app.mode(cx), IslandMode::Expanded);
    app.press(cx, "escape");
    assert_eq!(app.mode(cx), IslandMode::Compact);
}

#[gpui_kit::test]
async fn card_buttons_emit_actions(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.update(cx, |island, cx| island.show("tea", timer(), cx));
    app.click(cx, "island");

    app.click(cx, "PlayPause");
    assert!(matches!(
        app.island
            .read_with(cx, |island, _| island.activities()[0].1.clone()),
        Activity::Timer { running: false, .. }
    ));
    app.click(cx, "Stop");
    assert_eq!(app.mode(cx), IslandMode::Hidden);
    assert_eq!(
        *app.events.borrow(),
        [
            Harness::action("tea", IslandAction::PlayPause),
            Harness::action("tea", IslandAction::Stop),
        ]
    );
}

#[gpui_kit::test]
async fn arrows_switch_between_activities(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.update(cx, |island, cx| {
        island.show("tea", timer(), cx);
        let download = Activity::Download {
            name: "a.zip".into(),
            percent: 10,
        };
        island.show("assets", download, cx);
    });
    let island = app.island.clone();
    app.step(cx, move |window, cx| {
        window.focus(&island.focus_handle(cx), cx)
    });

    // The newest activity is in the pill: the card buttons act on it.
    app.press(cx, "right");
    app.press(cx, "enter");
    app.click(cx, "Stop");
    assert_eq!(
        *app.events.borrow(),
        [Harness::action("tea", IslandAction::Stop)]
    );
    assert_eq!(cx.read(|cx| app.island.read(cx).activities().len()), 1);
}

#[gpui_kit::test]
async fn accepting_a_call_turns_it_into_an_activity(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    let call = Alert::IncomingCall {
        name: "Alex Kim".into(),
    };
    app.update(cx, |island, cx| island.alert("call-1", call, cx));
    assert_eq!(app.mode(cx), IslandMode::Alert);

    // An incoming call doesn't close by itself or on Escape.
    cx.executor().advance_clock(Duration::from_secs(10));
    app.press(cx, "escape");
    assert_eq!(app.mode(cx), IslandMode::Alert);

    app.click(cx, "Accept");
    assert_eq!(app.mode(cx), IslandMode::Compact);
    assert!(matches!(
        cx.read(|cx| app.island.read(cx).activities()[0].1.clone()),
        Activity::Call { seconds: 0, .. }
    ));
    assert_eq!(
        *app.events.borrow(),
        [Harness::action("call-1", IslandAction::Accept)]
    );
}

#[gpui_kit::test]
async fn a_message_closes_by_itself(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    let message = Alert::Message {
        from: "Sam".into(),
        text: "Lunch?".into(),
    };
    app.update(cx, |island, cx| island.alert("msg-1", message, cx));
    assert_eq!(app.mode(cx), IslandMode::Alert);
    cx.executor().advance_clock(Duration::from_secs(5));
    app.step(cx, |_, _| {});
    assert_eq!(app.mode(cx), IslandMode::Hidden);
}

#[gpui_kit::test]
async fn a_ringing_call_is_not_replaced_by_other_alerts(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    let call = Alert::IncomingCall {
        name: "Alex Kim".into(),
    };
    app.update(cx, |island, cx| {
        island.alert("call-1", call, cx);
        let message = Alert::Message {
            from: "Sam".into(),
            text: "Lunch?".into(),
        };
        island.alert("msg-1", message, cx);
    });
    cx.executor().advance_clock(Duration::from_secs(5));
    app.click(cx, "Accept");
    assert_eq!(
        *app.events.borrow(),
        [Harness::action("call-1", IslandAction::Accept)]
    );
}

#[gpui_kit::test]
async fn an_open_card_keeps_its_activity(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    let download = |name: &str| Activity::Download {
        name: name.to_string().into(),
        percent: 10,
    };
    app.update(cx, |island, cx| {
        island.show("old", download("old.zip"), cx);
        island.show("tea", timer(), cx);
    });
    app.click(cx, "island");
    // A new activity arrives and an older one ends while the timer card is open.
    app.update(cx, |island, cx| {
        island.show("new", download("new.zip"), cx);
        island.remove("old", cx);
    });

    app.click(cx, "Stop");
    assert_eq!(
        *app.events.borrow(),
        [Harness::action("tea", IslandAction::Stop)]
    );
    // The button is gone; the keyboard still works on the island.
    let island = app.island.clone();
    let focused = cx
        .update_window(app.window, |_, window, cx| {
            island.focus_handle(cx).is_focused(window)
        })
        .unwrap();
    assert!(focused);
}

#[gpui_kit::test]
async fn clicking_a_message_dismisses_it(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    let message = Alert::Message {
        from: "Sam".into(),
        text: "Lunch?".into(),
    };
    app.update(cx, |island, cx| island.alert("msg-1", message, cx));
    app.click(cx, "island");
    assert_eq!(app.mode(cx), IslandMode::Hidden);
    assert_eq!(
        *app.events.borrow(),
        [Harness::action("msg-1", IslandAction::Dismiss)]
    );
}

#[gpui_kit::test]
async fn tab_reaches_the_island(cx: &mut TestAppContext) {
    let app = Harness::open(cx).await;
    app.update(cx, |island, cx| island.show("tea", timer(), cx));
    app.press(cx, "tab");
    app.press(cx, "enter");
    assert_eq!(app.mode(cx), IslandMode::Expanded);
}
