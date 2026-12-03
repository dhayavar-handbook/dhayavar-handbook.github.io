//! A pannable, zoomable box for maps: drag to pan, wheel to zoom around the
//! cursor, buttons for zoom and fit. The arithmetic is in
//! [`super::viewport_math`]; this file is the DOM around it.

use super::viewport_math::{Rect, View};
use leptos::html;
use leptos::prelude::*;

/// Screen distance a drag must cover before a click after it is ignored.
const DRAG_THRESHOLD: f64 = 5.0;
/// Zoom step of the buttons.
const BUTTON_ZOOM: f64 = 1.5;
/// Wheel notch to zoom: `exp(-delta * WHEEL_SPEED)`.
const WHEEL_SPEED: f64 = 0.0015;

/// The handle a page keeps to drive its [`Viewport`].
#[derive(Clone, Copy)]
pub struct ViewportCtl {
    view: RwSignal<View>,
    bounds: RwSignal<Rect>,
    el: NodeRef<html::Div>,
    /// A centering asked for by the page (a focused marker, "Locate"): done
    /// after every fit until the user pans or zooms, or the bounds change.
    pending: RwSignal<Option<((f64, f64), f64)>>,
    /// Screen distance moved since the pointer went down.
    moved: StoredValue<f64>,
}

impl ViewportCtl {
    /// A handle for content that spans `bounds` (world coordinates).
    pub fn new(bounds: Rect) -> Self {
        ViewportCtl {
            view: RwSignal::new(View::default()),
            bounds: RwSignal::new(bounds),
            el: NodeRef::new(),
            pending: RwSignal::new(None),
            moved: StoredValue::new(0.0),
        }
    }

    /// The current view (reactive).
    pub fn view(&self) -> Signal<View> {
        self.view.into()
    }

    /// Changes the area the content covers; the viewport fits it again and
    /// forgets an earlier centering request.
    pub fn set_bounds(&self, bounds: Rect) {
        self.pending.set(None);
        self.bounds.set(bounds);
    }

    fn size(&self) -> (f64, f64) {
        self.el
            .get_untracked()
            .map(|e| (f64::from(e.client_width()), f64::from(e.client_height())))
            .filter(|(w, h)| *w > 0.0 && *h > 0.0)
            .unwrap_or((800.0, 600.0))
    }

    /// Shows the whole content.
    pub fn fit(&self) {
        self.pending.set(None);
        let (bounds, size) = (self.bounds.get_untracked(), self.size());
        self.view.set(View::fit(bounds, size, 12.0));
    }

    /// Zooms by `factor` around the middle of the viewport.
    pub fn zoom_by(&self, factor: f64) {
        self.pending.set(None);
        let size = self.size();
        self.view.update(|v| *v = v.zoom_at((size.0 / 2.0, size.1 / 2.0), factor));
    }

    /// Puts world point `p` in the middle at zoom `scale`. If the viewport is
    /// not laid out yet this happens right after its first fit.
    pub fn focus_when_ready(&self, p: (f64, f64), scale: f64) {
        self.pending.set(Some((p, scale)));
        if self.el.get_untracked().is_some() {
            self.apply_pending();
        }
    }

    /// Puts world point `p` in the middle, keeping the zoom.
    pub fn center_on(&self, p: (f64, f64)) {
        let (bounds, size) = (self.bounds.get_untracked(), self.size());
        self.view.update(|v| *v = v.center_on(p, size, bounds));
    }

    fn apply_pending(&self) {
        if let Some((p, scale)) = self.pending.get_untracked() {
            let (bounds, size) = (self.bounds.get_untracked(), self.size());
            let base = View { scale, ..View::default() };
            self.view.set(base.center_on(p, size, bounds));
        }
    }

    /// True right after a drag: a click that ends a drag must not open
    /// whatever is under the pointer. Call from click handlers.
    pub fn was_drag(&self) -> bool {
        self.moved.get_value() > DRAG_THRESHOLD
    }
}

#[component]
pub fn Viewport(
    ctl: ViewportCtl,
    /// Accessible name of the map area.
    #[prop(into)]
    label: String,
    children: Children,
) -> impl IntoView {
    // Fit when the content first has a size and whenever its bounds change.
    Effect::new(move |_| {
        ctl.bounds.track();
        if ctl.el.get().is_some() {
            let want = ctl.pending.get_untracked();
            ctl.fit();
            ctl.pending.set(want);
            ctl.apply_pending();
        }
    });

    let last = StoredValue::new(None::<(f64, f64)>);
    let on_down = move |e: web_sys::PointerEvent| {
        if e.button() == 0 {
            ctl.moved.set_value(0.0);
            last.set_value(Some((f64::from(e.client_x()), f64::from(e.client_y()))));
        }
    };
    let on_move = move |e: web_sys::PointerEvent| {
        let Some((lx, ly)) = last.get_value() else { return };
        ctl.pending.set(None);
        let (x, y) = (f64::from(e.client_x()), f64::from(e.client_y()));
        ctl.view.update(|v| *v = v.pan(x - lx, y - ly));
        let moved = ctl.moved.get_value() + (x - lx).abs() + (y - ly).abs();
        ctl.moved.set_value(moved);
        last.set_value(Some((x, y)));
        // Past the threshold the drag owns the pointer, so it keeps panning
        // outside the box. Before that clicks must reach markers and links.
        if moved > DRAG_THRESHOLD {
            if let Some(el) = ctl.el.get_untracked() {
                let _ = el.set_pointer_capture(e.pointer_id());
            }
        }
    };
    let on_up = move |_: web_sys::PointerEvent| last.set_value(None);
    let on_wheel = move |e: web_sys::WheelEvent| {
        e.prevent_default();
        ctl.pending.set(None);
        let origin = ctl
            .el
            .get_untracked()
            .map(|el| {
                let r = el.get_bounding_client_rect();
                (r.left(), r.top())
            })
            .unwrap_or((0.0, 0.0));
        let cursor = (f64::from(e.client_x()) - origin.0, f64::from(e.client_y()) - origin.1);
        let factor = (-e.delta_y() * WHEEL_SPEED).exp();
        ctl.view.update(|v| *v = v.zoom_at(cursor, factor));
    };

    let transform = move || {
        let v = ctl.view.get();
        format!("transform:translate({}px,{}px) scale({})", v.tx, v.ty, v.scale)
    };

    view! {
        <div class="viewport" data-viewport node_ref=ctl.el role="application" aria-label=label
            on:dragstart=|e: web_sys::DragEvent| e.prevent_default() on:pointerdown=on_down on:pointermove=on_move on:pointerup=on_up on:pointercancel=on_up on:wheel=on_wheel>
            <div class="viewport-content" data-viewport-content style=transform>{children()}</div>
            <div class="viewport-controls">
                <button type="button" aria-label="Zoom in" on:click=move |_| ctl.zoom_by(BUTTON_ZOOM)>"+"</button>
                <button type="button" aria-label="Zoom out" on:click=move |_| ctl.zoom_by(1.0 / BUTTON_ZOOM)>"−"</button>
                <button type="button" aria-label="Show everything" on:click=move |_| ctl.fit()>"Fit"</button>
            </div>
        </div>
    }
}

