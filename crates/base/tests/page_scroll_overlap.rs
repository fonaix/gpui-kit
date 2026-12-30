#![cfg(not(feature = "gpui-fast"))]

use gpui::{
    Context, InteractiveElement as _, IntoElement, PageScrollSettings, ParentElement as _, Render,
    ScrollDelta, ScrollEvent, ScrollHandle, StatefulInteractiveElement as _, Styled as _,
    TestAppContext, TouchPhase, Window, div, point, px,
};
use gpui_base::ScrollBounce;

struct Viewport(ScrollHandle);

impl Render for Viewport {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size(px(200.)).line_height(px(16.)).child(
            ScrollBounce::new(
                "page-wheel",
                &self.0,
                div()
                    .id("viewport")
                    .size(px(200.))
                    .overflow_y_scroll()
                    .track_scroll(&self.0)
                    .child(div().h(px(2000.)).w_full()),
            )
            .enabled(false)
            .scroll_wheel(true),
        )
    }
}

#[gpui::test]
fn scroll_bounce_honors_runtime_page_overlap_and_preserves_other_units(cx: &mut TestAppContext) {
    let handle = ScrollHandle::new();
    let (_, mut view) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| Viewport(handle)
    });
    let line_height = view.update(|window, cx| {
        window.draw(cx).clear(cx);
        f32::from(window.line_height())
    });
    for (overlap, delta, expected) in [
        (
            3,
            ScrollDelta::Pages(point(0., -1.)),
            -(200. - (3. * line_height).min(100.)).max(line_height),
        ),
        (0, ScrollDelta::Pages(point(0., -1.)), -200.),
        (
            8,
            ScrollDelta::Pages(point(0., -1.)),
            -(200. - (8. * line_height).min(100.)).max(line_height),
        ),
        (0, ScrollDelta::Lines(point(0., -3.)), -3. * line_height),
        (8, ScrollDelta::Lines(point(0., -3.)), -3. * line_height),
        (0, ScrollDelta::Pixels(point(px(0.), px(-30.))), -30.),
        (8, ScrollDelta::Pixels(point(px(0.), px(-30.))), -30.),
    ] {
        handle.set_offset(point(px(0.), px(0.)));
        view.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        // Change the global after paint: an existing listener must read the new value.
        view.update(|_, cx| {
            cx.set_global(PageScrollSettings {
                page_scroll_overlap_lines: overlap,
            })
        });
        view.simulate_event(ScrollEvent {
            position: point(px(100.), px(100.)),
            delta,
            touch_phase: TouchPhase::Started,
            ..Default::default()
        });
        view.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            handle.offset().y,
            px(expected),
            "overlap: {overlap}, input: {delta:?}"
        );
    }
}
