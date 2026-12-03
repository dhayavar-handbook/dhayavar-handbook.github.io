//! Pan and zoom arithmetic for the map viewports, free of the DOM so it can
//! be tested natively.
//!
//! A [`View`] maps world coordinates (map pixels) to screen coordinates:
//! `screen = world * scale + (tx, ty)`.

/// A rectangle in world coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Rect { x, y, w, h }
    }

    pub fn center(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

/// Smallest and largest zoom the viewport allows.
pub const MIN_SCALE: f64 = 0.02;
pub const MAX_SCALE: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub scale: f64,
    pub tx: f64,
    pub ty: f64,
}

impl Default for View {
    fn default() -> Self {
        View { scale: 1.0, tx: 0.0, ty: 0.0 }
    }
}

impl View {
    /// The world point under screen point `p`.
    pub fn to_world(&self, p: (f64, f64)) -> (f64, f64) {
        ((p.0 - self.tx) / self.scale, (p.1 - self.ty) / self.scale)
    }

    /// The screen point of world point `w`.
    pub fn to_screen(&self, w: (f64, f64)) -> (f64, f64) {
        (w.0 * self.scale + self.tx, w.1 * self.scale + self.ty)
    }

    /// Zooms by `factor` (clamped to [`MIN_SCALE`], [`MAX_SCALE`]) keeping the
    /// world point under `cursor` where it is on screen.
    pub fn zoom_at(self, cursor: (f64, f64), factor: f64) -> View {
        let scale = (self.scale * factor).clamp(MIN_SCALE, MAX_SCALE);
        let world = self.to_world(cursor);
        View { scale, tx: cursor.0 - world.0 * scale, ty: cursor.1 - world.1 * scale }
    }

    /// Moves the view by a screen distance (dragging).
    pub fn pan(self, dx: f64, dy: f64) -> View {
        View { tx: self.tx + dx, ty: self.ty + dy, ..self }
    }

    /// The zoom at which `bounds` just fits a viewport of `size` (with `pad`
    /// screen pixels around), centered. Never zooms in past 1:1 for a small
    /// area: a 200 px map is not blown up to the whole screen.
    pub fn fit(bounds: Rect, size: (f64, f64), pad: f64) -> View {
        let avail = ((size.0 - 2.0 * pad).max(1.0), (size.1 - 2.0 * pad).max(1.0));
        let scale = (avail.0 / bounds.w.max(1.0)).min(avail.1 / bounds.h.max(1.0)).clamp(MIN_SCALE, 1.0);
        View::centered_on(bounds.center(), scale, size)
    }

    fn centered_on(world: (f64, f64), scale: f64, size: (f64, f64)) -> View {
        View { scale, tx: size.0 / 2.0 - world.0 * scale, ty: size.1 / 2.0 - world.1 * scale }
    }

    /// Puts world point `p` at the center of the viewport, keeping the zoom.
    /// A point outside `bounds` is first moved onto its edge, so the view
    /// never centers on empty space.
    pub fn center_on(self, p: (f64, f64), size: (f64, f64), bounds: Rect) -> View {
        let p = (p.0.clamp(bounds.x, bounds.x + bounds.w), p.1.clamp(bounds.y, bounds.y + bounds.h));
        View::centered_on(p, self.scale, size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (f64, f64) = (800.0, 600.0);

    fn close(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
    }

    #[test]
    fn zoom_keeps_cursor_point_fixed() {
        let view = View { scale: 0.5, tx: -120.0, ty: 40.0 };
        let cursor = (333.0, 222.0);
        let before = view.to_world(cursor);
        for factor in [1.25, 0.8, 3.0, 0.1] {
            let zoomed = view.zoom_at(cursor, factor);
            assert!(close(zoomed.to_world(cursor), before), "factor {factor}");
            assert!(close(zoomed.to_screen(before), cursor));
        }
    }

    #[test]
    fn zoom_is_clamped_and_still_keeps_the_cursor_point() {
        let view = View { scale: 3.9, tx: 10.0, ty: 10.0 };
        let zoomed = view.zoom_at((100.0, 100.0), 10.0);
        assert_eq!(zoomed.scale, MAX_SCALE);
        assert!(close(zoomed.to_world((100.0, 100.0)), view.to_world((100.0, 100.0))));
        assert_eq!(View::default().zoom_at((0.0, 0.0), 1e-9).scale, MIN_SCALE);
    }

    #[test]
    fn fit_centers_bounds() {
        let bounds = Rect::new(1000.0, 2000.0, 4000.0, 1000.0);
        let v = View::fit(bounds, SIZE, 10.0);
        // The center of the bounds is the center of the viewport.
        assert!(close(v.to_screen(bounds.center()), (400.0, 300.0)));
        // The whole bounds is visible, with the padding, and touches it on the tight axis.
        let (tl, br) = (v.to_screen((bounds.x, bounds.y)), v.to_screen((bounds.x + bounds.w, bounds.y + bounds.h)));
        assert!(tl.0 >= 10.0 - 1e-9 && br.0 <= 790.0 + 1e-9 && tl.1 >= 10.0 - 1e-9 && br.1 <= 590.0 + 1e-9);
        assert!((br.0 - tl.0 - 780.0).abs() < 1e-9, "width is the tight axis");
    }

    #[test]
    fn fit_does_not_blow_up_a_small_area() {
        let v = View::fit(Rect::new(0.0, 0.0, 100.0, 100.0), SIZE, 0.0);
        assert_eq!(v.scale, 1.0);
        assert!(close(v.to_screen((50.0, 50.0)), (400.0, 300.0)));
    }

    #[test]
    fn center_on_clamps_to_map() {
        let bounds = Rect::new(0.0, 0.0, 960.0, 640.0);
        let view = View { scale: 2.0, tx: 0.0, ty: 0.0 };
        let inside = view.center_on((100.0, 200.0), SIZE, bounds);
        assert!(close(inside.to_screen((100.0, 200.0)), (400.0, 300.0)));
        assert_eq!(inside.scale, 2.0);
        // Far outside: centers on the nearest corner instead.
        let outside = view.center_on((5000.0, -300.0), SIZE, bounds);
        assert!(close(outside.to_screen((960.0, 0.0)), (400.0, 300.0)));
    }

    #[test]
    fn pan_moves_the_view_by_the_drag_distance() {
        let v = View { scale: 2.0, tx: 5.0, ty: 5.0 }.pan(10.0, -3.0);
        assert_eq!((v.tx, v.ty, v.scale), (15.0, 2.0, 2.0));
    }
}
