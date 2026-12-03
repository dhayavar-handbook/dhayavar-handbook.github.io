//! Which rows of a long table to put in the DOM.
//!
//! Rows have one fixed height, so the visible slice follows from the scroll
//! offset alone; the rows above and below are replaced by spacers.

use std::ops::Range;

/// Rows rendered when `row_h` is unusable (zero, negative, not a number).
const FALLBACK_ROWS: usize = 50;

/// The rows to render: those that intersect the viewport
/// (`scroll_top .. scroll_top + viewport_h`, in px, for rows `row_h` px high)
/// plus `overscan` rows on both sides. Always a valid range into `0..total`
/// (`start <= end <= total`), however far the offset has run past the end.
///
/// A sticky header takes room above the first row, which shifts rows down by
/// its height; `overscan` absorbs that (it is about one row).
pub fn window(
    scroll_top: f64,
    viewport_h: f64,
    row_h: f64,
    total: usize,
    overscan: usize,
) -> Range<usize> {
    if total == 0 {
        return 0..0;
    }
    if !(row_h.is_finite() && row_h > 0.0) {
        return 0..total.min(FALLBACK_ROWS);
    }
    let top = if scroll_top.is_finite() {
        scroll_top.max(0.0)
    } else {
        0.0
    };
    let height = if viewport_h.is_finite() {
        viewport_h.max(0.0)
    } else {
        0.0
    };
    // `as usize` saturates, so an absurd offset cannot wrap.
    let first = (top / row_h).floor() as usize;
    let last = ((top + height) / row_h).ceil() as usize;
    let start = first.saturating_sub(overscan).min(total);
    let end = last.saturating_add(overscan).min(total).max(start);
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_never_exceeds_total() {
        for total in [0, 1, 7, 100] {
            for scroll in [0.0, 5.0, 999.0, 1e9] {
                let r = window(scroll, 300.0, 10.0, total, 5);
                assert!(
                    r.start <= r.end && r.end <= total,
                    "total {total} scroll {scroll}: {r:?}"
                );
            }
        }
        // Scrolled far past the end: empty, at the end, not a panic.
        assert_eq!(window(1e12, 300.0, 10.0, 100, 5), 100..100);
    }

    #[test]
    fn window_includes_overscan_both_sides() {
        // Rows 100..110 are in view (offset 1000, 100 px tall, 10 px rows).
        assert_eq!(window(1000.0, 100.0, 10.0, 1000, 0), 100..110);
        assert_eq!(window(1000.0, 100.0, 10.0, 1000, 5), 95..115);
    }

    #[test]
    fn window_at_the_top_and_bottom_is_clamped_not_shifted() {
        assert_eq!(window(0.0, 100.0, 10.0, 1000, 5), 0..15);
        assert_eq!(window(9950.0, 100.0, 10.0, 1000, 5), 990..1000);
    }

    #[test]
    fn a_partly_visible_row_counts() {
        // Offset 1005 shows the lower part of row 100 and the top of row 110.
        assert_eq!(window(1005.0, 100.0, 10.0, 1000, 0), 100..111);
    }

    #[test]
    fn window_for_zero_rows_is_empty() {
        assert_eq!(window(0.0, 300.0, 10.0, 0, 5), 0..0);
        assert_eq!(window(500.0, 300.0, 10.0, 0, 5), 0..0);
    }

    #[test]
    fn unusable_inputs_stay_in_bounds() {
        for (scroll, view, row_h) in [
            (f64::NAN, 100.0, 10.0),
            (-50.0, 100.0, 10.0),
            (0.0, f64::NAN, 10.0),
            (0.0, 100.0, 0.0),
            (0.0, 100.0, -3.0),
            (0.0, 100.0, f64::NAN),
        ] {
            let r = window(scroll, view, row_h, 1900, 5);
            assert!(
                r.start <= r.end && r.end <= 1900,
                "{scroll} {view} {row_h}: {r:?}"
            );
            assert!(r.len() <= 200, "{scroll} {view} {row_h}: {} rows", r.len());
        }
    }
}
