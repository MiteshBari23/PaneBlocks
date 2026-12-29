use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui_kit::component::TitleBar;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, SharedString, TestAppContext, Window,
    WindowBounds, WindowOptions, px, size,
};
use notification_centre::{CentreEvent, Filter, Item, NotificationCentre};

type Events = Rc<RefCell<Vec<CentreEvent>>>;

struct Harness {
    window: AnyWindowHandle,
    view: Entity<NotificationCentre>,
    events: Events,
}

impl Harness {
    async fn open(cx: &mut TestAppContext) -> Self {
        let events = Events::default();
        let sink = events.clone();
        let (window, view) = cx
            .update(|cx| {
                gpui_kit::init(cx);
                notification_centre::init(cx);
                let bounds = Bounds::new(Default::default(), size(px(1000.), px(700.)));
                let options = WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..TitleBar::window_options()
                };
                gpui_kit::open_window(options, cx, move |window, cx| {
                    let view = cx.new(|cx| NotificationCentre::new(window, cx));
                    cx.subscribe(&view, move |_, event: &CentreEvent, _| {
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

    fn click(&self, cx: &mut TestAppContext, id: impl Into<gpui_kit::ElementId>) {
        let id = id.into();
        self.step(cx, |window, cx| window.click(id, cx));
    }

    fn push(&self, cx: &mut TestAppContext, item: Item) {
        let view = self.view.clone();
        self.step(cx, |window, cx| {
            view.update(cx, |centre, cx| centre.push(item, window, cx))
        });
    }

    fn read<R>(&self, cx: &mut TestAppContext, f: impl FnOnce(&NotificationCentre) -> R) -> R {
        cx.read(|cx| f(self.view.read(cx)))
    }

    fn selected(&self, cx: &mut TestAppContext) -> Option<String> {
        self.read(cx, |c| c.selected().map(|item| item.id.to_string()))
    }

    fn take_events(&self) -> Vec<CentreEvent> {
        std::mem::take(&mut self.events.borrow_mut())
    }
}

fn id(id: &str) -> SharedString {
    SharedString::from(id.to_string())
}

#[gpui_kit::test]
async fn alt_n_opens_the_panel_and_escape_closes_it(cx: &mut TestAppContext) {
    let h = Harness::open(cx).await;
    assert!(!h.read(cx, |c| c.is_open()));

    h.press(cx, "alt-n");
    assert!(h.read(cx, |c| c.is_open()));
    assert_eq!(
        h.selected(cx).as_deref(),
        Some("n1"),
        "the newest is selected"
    );

    // The list has focus, so its keys work straight away.
    h.press(cx, "down");
    assert_eq!(h.selected(cx).as_deref(), Some("n2"));

    h.press(cx, "escape");
    assert!(!h.read(cx, |c| c.is_open()));

    // Focus went back to the window, so Alt+N still works.
    h.press(cx, "alt-n");
    assert!(h.read(cx, |c| c.is_open()));
    assert_eq!(
        h.selected(cx).as_deref(),
        Some("n1"),
        "reopening starts at the top"
    );
}

#[gpui_kit::test]
async fn the_bell_opens_and_closes_the_panel(cx: &mut TestAppContext) {
    let h = Harness::open(cx).await;
    h.click(cx, "bell");
    assert!(h.read(cx, |c| c.is_open()));
    h.click(cx, "close-panel");
    assert!(!h.read(cx, |c| c.is_open()));
}

#[gpui_kit::test]
async fn enter_opens_and_marks_read(cx: &mut TestAppContext) {
    let h = Harness::open(cx).await;
    h.press(cx, "alt-n");
    h.press(cx, "down");
    h.press(cx, "enter");
    assert_eq!(
        h.take_events(),
        vec![
            CentreEvent::ReadChanged {
                id: id("n2"),
                read: true
            },
            CentreEvent::Opened(id("n2")),
        ]
    );
    assert_eq!(h.read(cx, |c| c.unread_count()), 2);

    // Opening a read one again only reports the open.
    h.press(cx, "enter");
    assert_eq!(h.take_events(), vec![CentreEvent::Opened(id("n2"))]);
}

#[gpui_kit::test]
async fn r_toggles_read_and_shift_r_marks_all(cx: &mut TestAppContext) {
    let h = Harness::open(cx).await;
    h.press(cx, "alt-n");
    h.press(cx, "r");
    h.press(cx, "r");
    assert_eq!(
        h.take_events(),
        vec![
            CentreEvent::ReadChanged {
                id: id("n1"),
                read: true
            },
            CentreEvent::ReadChanged {
                id: id("n1"),
                read: false
            },
        ]
    );

    h.press(cx, "shift-r");
    assert_eq!(h.read(cx, |c| c.unread_count()), 0);
    assert_eq!(h.take_events().len(), 3, "one event for each of n1, n2, n5");
}

#[gpui_kit::test]
async fn delete_dismisses_and_the_selection_stays_in_range(cx: &mut TestAppContext) {
    let h = Harness::open(cx).await;
    h.press(cx, "alt-n");
    h.press(cx, "end");
    assert_eq!(h.selected(cx).as_deref(), Some("n7"));

    h.press(cx, "delete");
    assert_eq!(h.take_events(), vec![CentreEvent::Dismissed(id("n7"))]);
    assert_eq!(
        h.selected(cx).as_deref(),
        Some("n6"),
        "moves up to the new last one"
    );
    assert_eq!(h.read(cx, |c| c.items().len()), 6);
}

#[gpui_kit::test]
async fn a_runs_the_action_only_when_there_is_one(cx: &mut TestAppContext) {
    let h = Harness::open(cx).await;
    h.press(cx, "alt-n");
    h.press(cx, "a");
    assert_eq!(
        h.take_events(),
        vec![
            CentreEvent::ReadChanged {
                id: id("n1"),
                read: true
            },
            CentreEvent::Action(id("n1")),
        ]
    );

    // n4 ("128 files synced") has no action button.
    for _ in 0..3 {
        h.press(cx, "down");
    }
    assert_eq!(h.selected(cx).as_deref(), Some("n4"));
    h.press(cx, "a");
    assert!(h.take_events().is_empty());
}

#[gpui_kit::test]
async fn s_snoozes_and_the_timer_brings_it_back(cx: &mut TestAppContext) {
    let h = Harness::open(cx).await;
    h.press(cx, "alt-n");
    h.press(cx, "s");
    assert!(h.read(cx, |c| c.is_snoozing()));

    // Down moves through the choices while they show: 1 hour → 4 hours.
    h.press(cx, "down");
    h.press(cx, "enter");
    assert_eq!(
        h.take_events(),
        vec![CentreEvent::Snoozed {
            id: id("n1"),
            duration: Duration::from_secs(4 * 60 * 60)
        }]
    );
    assert_eq!(h.selected(cx).as_deref(), Some("n2"));
    assert_eq!(h.read(cx, |c| c.snoozed().count()), 1);

    cx.executor()
        .advance_clock(Duration::from_secs(4 * 60 * 60));
    h.step(cx, |_, _| {});
    assert_eq!(h.take_events(), vec![CentreEvent::Unsnoozed(id("n1"))]);
    let first = h.read(cx, |c| c.items()[0].clone());
    assert_eq!((first.id.as_ref(), first.read), ("n1", false));
    assert_eq!(h.read(cx, |c| c.snoozed().count()), 0);
}

#[gpui_kit::test]
async fn escape_cancels_the_snooze_choice_before_closing(cx: &mut TestAppContext) {
    let h = Harness::open(cx).await;
    h.press(cx, "alt-n");
    h.press(cx, "s");
    h.press(cx, "escape");
    assert!(!h.read(cx, |c| c.is_snoozing()));
    assert!(
        h.read(cx, |c| c.is_open()),
        "first Escape only closes the choices"
    );
    h.press(cx, "escape");
    assert!(!h.read(cx, |c| c.is_open()));
    assert!(h.take_events().is_empty());
}

#[gpui_kit::test]
async fn the_unread_filter_hides_read_ones(cx: &mut TestAppContext) {
    let h = Harness::open(cx).await;
    h.press(cx, "alt-n");
    h.click(cx, ("filter", 1usize));
    assert_eq!(h.read(cx, |c| c.filter()), Filter::Unread);
    let ids = h.read(cx, |c| {
        c.visible()
            .iter()
            .map(|item| item.id.to_string())
            .collect::<Vec<_>>()
    });
    assert_eq!(ids, ["n1", "n2", "n5"]);

    // Reading one takes it out of the view; the selection moves on.
    h.press(cx, "r");
    assert_eq!(h.selected(cx).as_deref(), Some("n2"));
}

#[gpui_kit::test]
async fn a_new_one_while_open_keeps_the_same_selection(cx: &mut TestAppContext) {
    let h = Harness::open(cx).await;
    h.press(cx, "alt-n");
    h.press(cx, "down");
    h.push(cx, Item::new("new", "Chat", "Hi"));
    assert_eq!(h.read(cx, |c| c.items()[0].id.to_string()), "new");
    assert_eq!(h.selected(cx).as_deref(), Some("n2"));
    assert_eq!(h.read(cx, |c| c.unread_count()), 4);
}

#[gpui_kit::test]
async fn do_not_disturb_is_reported(cx: &mut TestAppContext) {
    let h = Harness::open(cx).await;
    h.click(cx, "dnd");
    assert!(h.read(cx, |c| c.is_dnd()));
    // Notifications still land in the list.
    h.push(cx, Item::new("quiet", "Chat", "Hi"));
    assert_eq!(h.read(cx, |c| c.unread_count()), 4);
    h.click(cx, "dnd");
    assert_eq!(
        h.take_events(),
        vec![
            CentreEvent::DndChanged(true),
            CentreEvent::DndChanged(false)
        ]
    );
}
