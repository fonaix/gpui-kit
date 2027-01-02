//! Steering between an open menu row and its child.
use gpui::{
    App, Bounds, DispatchPhase, ElementId, IntoElement, MouseDownEvent, MouseExitEvent,
    MouseMoveEvent, Pixels, Point, Styled, Task, Window, canvas, px,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use web_time::Instant;

const DWELL: Duration = Duration::from_millis(300);

type Handler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

#[derive(Default)]
struct State {
    sample: Cell<Option<Point<Pixels>>>,
    moved_at: Cell<Option<Instant>>,
    origin: Cell<Option<Point<Pixels>>>,
    last: Cell<Point<Pixels>>,
    panel: Cell<Bounds<Pixels>>,
    pending: RefCell<Option<(ElementId, Handler)>>,
    timer: RefCell<Option<Task<()>>>,
}

/// Share one handle between an open submenu's trigger, panel and sibling hover
/// handlers. Use the default (inactive) handle while there is no open child.
/// Clicks and keyboard actions should always go straight to the menu.
#[derive(Clone, Default)]
pub struct SubmenuAim(Option<Rc<State>>);

impl SubmenuAim {
    /// Key by the open trigger. Removing or replacing it drops its pending hover.
    pub fn new(id: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> Self {
        let state = window.use_keyed_state(id, cx, |_, _| Rc::new(State::default()));
        Self(Some(state.read(cx).clone()))
    }

    /// Add to the selected row as an absolute, non-interactive child.
    pub fn trigger(&self) -> impl IntoElement + use<> {
        let state = self.0.clone();
        canvas(
            |bounds, _, _| bounds,
            move |_, bounds, window, cx| {
                let Some(state) = state else { return };
                let position = window.mouse_position();
                if bounds.contains(&position) && !window.last_input_was_keyboard() {
                    state.start(position, cx);
                }
                let reset = state.clone();
                window.on_mouse_event(move |_: &MouseDownEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture {
                        reset.cancel();
                    }
                });
                let reset = state.clone();
                window.on_mouse_event(move |_: &MouseExitEvent, _, _, _| reset.cancel());
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        state.moved(event.position, bounds, window, cx);
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// Add to the child panel to observe its actual placement after flipping,
    /// clamping and scrolling.
    pub fn panel(&self) -> impl IntoElement + use<> {
        let state = self.0.clone();
        canvas(
            move |bounds, _, _| {
                if let Some(state) = state {
                    state.panel.set(bounds);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// Wrap a row's hover listener. A leave only cancels that row's request,
    /// since GPUI can deliver the next row's enter before the previous leave.
    pub fn on_hover(
        &self,
        id: impl Into<ElementId>,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
        let id = id.into();
        let state = self.0.clone();
        let handler: Handler = Rc::new(handler);
        move |hovered, window, cx| {
            if let Some(state) = &state {
                if *hovered && state.aiming() {
                    state.pending.replace(Some((id.clone(), handler.clone())));
                    state.arm(window, cx);
                    return;
                }
                if state
                    .pending
                    .borrow()
                    .as_ref()
                    .is_some_and(|(row, _)| row == &id)
                {
                    state.clear_pending();
                }
            }
            handler(hovered, window, cx);
        }
    }
}

impl State {
    fn start(&self, position: Point<Pixels>, cx: &App) {
        // Keep some history inside the trigger. At pixel resolution the first
        // step over its edge can be purely vertical even on a diagonal path.
        let now = cx.background_executor().now();
        let last = self.last.get();
        if self.origin.get().is_none()
            || self.aiming()
            || self.moved_at.get().is_none_or(|at| now - at > DWELL)
        {
            self.sample.set(Some(position));
        } else if self
            .sample
            .get()
            .is_some_and(|p| (p.x - position.x).abs() > px(32.))
        {
            self.sample.set(Some(last));
        }
        if position != last || self.origin.get().is_none() {
            self.moved_at.set(Some(now));
        }
        self.clear_pending();
        self.origin.set(Some(position));
        self.last.set(position);
    }

    fn clear_pending(&self) {
        self.pending.take();
        self.timer.take();
    }

    fn cancel(&self) {
        self.origin.set(None);
        self.clear_pending();
    }

    fn aiming(&self) -> bool {
        self.origin
            .get()
            .is_some_and(|origin| origin != self.last.get())
    }

    fn moved(
        self: &Rc<Self>,
        p: Point<Pixels>,
        row: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if row.contains(&p) {
            self.start(p, cx);
            return;
        }
        let Some(mut origin) = self.origin.get() else {
            return;
        };
        let panel = self.panel.get();
        if panel.contains(&p) {
            self.cancel();
            return;
        }
        let now = cx.background_executor().now();
        if let Some(sample) = self.sample.take()
            && self.moved_at.get().is_some_and(|at| now - at <= DWELL)
        {
            origin = sample;
            self.origin.set(Some(origin));
        }
        let last = self.last.replace(p);
        if p == last {
            return;
        }
        self.moved_at.set(Some(now));
        if !towards(origin, last, p, panel) {
            self.origin.set(None);
            if self.pending.borrow().is_some() {
                // Let this move's leave event discard a row that was crossed.
                let state = self.clone();
                window.defer(cx, move |window, cx| state.apply(window, cx));
            }
        }
    }

    fn arm(self: &Rc<Self>, window: &Window, cx: &App) {
        // Recheck the idle time instead of spawning a task per mouse move.
        if self.timer.borrow().is_some() {
            return;
        }
        let state = Rc::downgrade(self);
        self.timer.replace(Some(window.spawn(cx, async move |cx| {
            let mut delay = DWELL;
            loop {
                cx.background_executor().timer(delay).await;
                let Some(state) = state.upgrade() else { break };
                if let Some(at) = state.moved_at.get() {
                    delay = DWELL.saturating_sub(cx.background_executor().now() - at);
                    if !delay.is_zero() {
                        continue;
                    }
                }
                _ = cx.update(|window, cx| state.apply(window, cx));
                break;
            }
        })));
    }

    fn apply(&self, window: &mut Window, cx: &mut App) {
        let pending = self.pending.take();
        self.cancel();
        if let Some((_, handler)) = pending
            && !window.last_input_was_keyboard()
            && !cx.has_active_drag()
        {
            handler(&true, window, cx);
        }
    }
}

// Project the pointer ray onto the near edge. Keep the origin fixed as it
// crosses rows, but require continuing horizontal progress toward the child.
fn towards(
    origin: Point<Pixels>,
    last: Point<Pixels>,
    p: Point<Pixels>,
    panel: Bounds<Pixels>,
) -> bool {
    let edge = if origin.x < panel.left() {
        panel.left()
    } else if origin.x > panel.right() {
        panel.right()
    } else {
        return false;
    };
    let distance = edge - origin.x;
    let progress = (p.x - origin.x) / distance;
    if panel.size.height <= px(0.)
        || !(0.0..=1.0).contains(&progress)
        || progress == 0.
        || (p.x - last.x) / distance < 0.
        || (p.x == last.x && (p.y - last.y).abs() > px(4.))
    {
        return false;
    }
    let y = origin.y + (p.y - origin.y) / progress;
    y >= panel.top() - px(6.) && y <= panel.bottom() + px(6.)
}
