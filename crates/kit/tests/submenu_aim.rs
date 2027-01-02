#![cfg(all(
    feature = "component",
    feature = "test-support",
    not(feature = "gpui-fast")
))]

use gpui_kit::{
    Context, Entity, Focusable, TestAppContext, VisualTestContext, Window, anchored,
    component::menu::{PopupMenu, PopupMenuAppearance, PopupMenuItem},
    deferred, div, point,
    prelude::*,
    px, size,
};
use std::time::Duration;

struct Host(Entity<PopupMenu>, f32, f32);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(deferred(
            anchored()
                .position(point(px(self.1), px(self.2 - 30.)))
                .child(self.0.clone()),
        ))
    }
}

fn setup(cx: &mut TestAppContext, x: f32) -> VisualTestContext {
    positioned(cx, x, 40.)
}

fn positioned(cx: &mut TestAppContext, x: f32, y: f32) -> VisualTestContext {
    cx.update(gpui_kit::init);
    let (_, mut cx) = cx.add_window_view(move |window, cx| {
        let popup = PopupMenu::build(window, cx, |menu, window, cx| {
            menu.min_w(px(200.))
                .item(PopupMenuItem::new("Layout"))
                .appearance(PopupMenuAppearance::new().row_height(px(30.)))
                .submenu("Theme", window, cx, |mut menu, _, _| {
                    for _ in 0..6 {
                        menu = menu.item(PopupMenuItem::new("Theme option"));
                    }
                    menu.item(PopupMenuItem::element(|_, _| {
                        div()
                            .id("dark")
                            .debug_selector(|| "dark".into())
                            .size_full()
                    }))
                })
                .submenu("Terminal", window, cx, |menu, _, _| {
                    menu.item(PopupMenuItem::new("Encoding"))
                })
                .item(PopupMenuItem::new("Zoom"))
        });
        window.focus(&popup.focus_handle(cx), cx);
        Host(popup, x, y)
    });
    cx.simulate_resize(size(px(740.), px(440.)));
    draw(&mut cx);
    hover(&mut cx, x + 100., y + 20.);
    assert!(cx.debug_bounds("dark").is_some());
    cx
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn hover(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_mouse_move(point(px(x), px(y)), None, Default::default());
    draw(cx);
}

#[gpui_kit::test]
fn diagonal_crosses_siblings_and_enters_child(cx: &mut TestAppContext) {
    let ref mut cx = setup(cx, 40.);
    let target = cx.debug_bounds("dark").unwrap().center();
    hover(cx, 165., 90.);
    assert!(cx.debug_bounds("dark").is_some());
    hover(cx, 200., 120.);
    assert!(cx.debug_bounds("dark").is_some());
    cx.simulate_mouse_move(target, None, Default::default());
    cx.advance_clock(Duration::from_millis(400));
    draw(cx);
    assert!(cx.debug_bounds("dark").is_some());
}

#[gpui_kit::test]
fn vertical_switch_is_immediate(cx: &mut TestAppContext) {
    let ref mut cx = setup(cx, 40.);
    hover(cx, 140., 90.);
    assert!(cx.debug_bounds("dark").is_none());
}

#[gpui_kit::test]
fn flipped_child_is_protected_until_pointer_stops(cx: &mut TestAppContext) {
    let ref mut cx = setup(cx, 500.);
    assert!(cx.debug_bounds("dark").unwrap().right() < px(500.));
    hover(cx, 570., 90.);
    assert!(cx.debug_bounds("dark").is_some());
    cx.advance_clock(Duration::from_millis(310));
    draw(cx);
    assert!(cx.debug_bounds("dark").is_none());
}

#[gpui_kit::test]
fn small_steps_and_pauses_while_crossing_rows(cx: &mut TestAppContext) {
    let ref mut cx = setup(cx, 40.);
    for i in 1..=42 {
        // Each pixel of horizontal movement is followed by a vertical step.
        hover(cx, 140. + i as f32, 59. + i as f32);
        hover(cx, 140. + i as f32, 60. + i as f32);
        cx.advance_clock(Duration::from_millis(16));
        assert!(cx.debug_bounds("dark").is_some(), "step {i}");
    }
    cx.advance_clock(Duration::from_millis(310));
    draw(cx);
    assert!(cx.debug_bounds("dark").is_none());
}

#[gpui_kit::test]
fn reversing_within_a_sibling_row_switches_immediately(cx: &mut TestAppContext) {
    let ref mut cx = setup(cx, 40.);
    hover(cx, 170., 90.);
    assert!(cx.debug_bounds("dark").is_some());
    hover(cx, 160., 90.);
    assert!(cx.debug_bounds("dark").is_none());
}

#[gpui_kit::test]
fn clicking_a_crossed_row_does_not_wait(cx: &mut TestAppContext) {
    let ref mut cx = setup(cx, 40.);
    hover(cx, 170., 90.);
    assert!(cx.debug_bounds("dark").is_some());
    cx.simulate_click(point(px(170.), px(90.)), Default::default());
    draw(cx);
    assert!(cx.debug_bounds("dark").is_none());
}

#[gpui_kit::test]
fn child_clamped_upwards_protects_the_row_above(cx: &mut TestAppContext) {
    let ref mut cx = positioned(cx, 40., 330.);
    hover(cx, 180., 320.);
    assert!(cx.debug_bounds("dark").is_some());
    cx.advance_clock(Duration::from_millis(310));
    draw(cx);
    assert!(cx.debug_bounds("dark").is_none());
}

#[gpui_kit::test]
fn leaving_the_parent_for_the_gutter_cancels_the_pending_row(cx: &mut TestAppContext) {
    let ref mut cx = setup(cx, 40.);
    hover(cx, 170., 90.);
    hover(cx, 239., 90.);
    cx.advance_clock(Duration::from_millis(310));
    draw(cx);
    assert!(cx.debug_bounds("dark").is_some());
}

#[gpui_kit::test]
fn keyboard_navigation_cancels_pending_hover(cx: &mut TestAppContext) {
    let ref mut cx = setup(cx, 40.);
    hover(cx, 170., 90.);
    cx.simulate_keystrokes("right");
    draw(cx);
    cx.advance_clock(Duration::from_millis(310));
    draw(cx);
    assert!(cx.debug_bounds("dark").is_some());
}

#[gpui_kit::test]
fn horizontal_route_still_enters_the_child(cx: &mut TestAppContext) {
    let ref mut cx = setup(cx, 40.);
    let target = cx.debug_bounds("dark").unwrap().center();
    hover(cx, 239., 60.);
    hover(cx, target.x.into(), 60.);
    cx.simulate_mouse_move(target, None, Default::default());
    draw(cx);
    assert!(cx.debug_bounds("dark").is_some());
}
