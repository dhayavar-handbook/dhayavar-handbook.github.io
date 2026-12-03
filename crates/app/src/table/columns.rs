//! Column definitions and the pure rules about which are shown.

use super::sort::SortKey;
use leptos::prelude::*;
use std::rc::Rc;

/// A named set of columns the table can switch between (for example
/// "Combat" or "Economy" on the items table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnGroup {
    pub id: &'static str,
    pub label: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Right,
}

/// How a column reads the value it sorts by.
pub(super) type KeyFn<T> = Rc<dyn Fn(&T) -> SortKey>;
/// How a column reads the text the filter searches.
pub(super) type TextFn<T> = Rc<dyn Fn(&T) -> String>;

/// One column of a [`super::DataTable`] whose rows are `T`.
///
/// Build it with [`Column::text`], [`Column::number`] or [`Column::custom`]
/// and adjust with the chained methods. `width` is in px and fixed: rows have
/// a fixed height and columns a fixed width, which is what lets the table
/// render only the rows in view without the layout shifting.
pub struct Column<T> {
    pub id: &'static str,
    pub label: &'static str,
    pub width: u32,
    pub group: Option<ColumnGroup>,
    /// Stays at the left edge while the table scrolls sideways. Sticky
    /// columns must be the first columns.
    pub sticky: bool,
    pub align: Align,
    pub(super) cell: Rc<dyn Fn(&T) -> AnyView>,
    pub(super) sort_key: Option<KeyFn<T>>,
    pub(super) search: Option<TextFn<T>>,
}

impl<T: 'static> Column<T> {
    /// A text column: shown, sortable (ignoring case) and searchable.
    pub fn text(
        id: &'static str,
        label: &'static str,
        width: u32,
        value: impl Fn(&T) -> String + 'static,
    ) -> Self {
        let value = Rc::new(value);
        let (shown, keyed, searched) = (value.clone(), value.clone(), value);
        Column {
            id,
            label,
            width,
            group: None,
            sticky: false,
            align: Align::Left,
            cell: Rc::new(move |row| shown(row).into_any()),
            sort_key: Some(Rc::new(move |row| {
                let text = keyed(row);
                if text.trim().is_empty() {
                    SortKey::Missing
                } else {
                    SortKey::text(&text)
                }
            })),
            search: Some(Rc::new(move |row| searched(row))),
        }
    }

    /// A number column, right-aligned: shown with [`format_number`], sorted
    /// numerically and searchable by its text. NaN shows as a dash and sorts
    /// last.
    pub fn number(
        id: &'static str,
        label: &'static str,
        width: u32,
        value: impl Fn(&T) -> f64 + 'static,
    ) -> Self {
        let value = Rc::new(value);
        let (shown, keyed, searched) = (value.clone(), value.clone(), value);
        Column {
            id,
            label,
            width,
            group: None,
            sticky: false,
            align: Align::Right,
            cell: Rc::new(move |row| format_number(shown(row)).into_any()),
            sort_key: Some(Rc::new(move |row| SortKey::Num(keyed(row)))),
            search: Some(Rc::new(move |row| format_number(searched(row)))),
        }
    }

    /// A column drawn by `cell` (icons, links, badges). Not sortable or
    /// searchable until [`Column::sort_by`] / [`Column::search_by`] say how.
    pub fn custom(
        id: &'static str,
        label: &'static str,
        width: u32,
        cell: impl Fn(&T) -> AnyView + 'static,
    ) -> Self {
        Column {
            id,
            label,
            width,
            group: None,
            sticky: false,
            align: Align::Left,
            cell: Rc::new(cell),
            sort_key: None,
            search: None,
        }
    }

    pub fn group(mut self, group: ColumnGroup) -> Self {
        self.group = Some(group);
        self
    }

    pub fn sticky(mut self) -> Self {
        self.sticky = true;
        self
    }

    pub fn align_right(mut self) -> Self {
        self.align = Align::Right;
        self
    }

    pub fn sort_by(mut self, key: impl Fn(&T) -> SortKey + 'static) -> Self {
        self.sort_key = Some(Rc::new(key));
        self
    }

    pub fn search_by(mut self, text: impl Fn(&T) -> String + 'static) -> Self {
        self.search = Some(Rc::new(text));
        self
    }
}

/// A number as a table cell: whole numbers without decimals, otherwise up to
/// two decimals without trailing zeros; NaN and infinities as a dash.
pub fn format_number(n: f64) -> String {
    if !n.is_finite() {
        return "–".to_string();
    }
    if n.fract() == 0.0 {
        return format!("{n:.0}");
    }
    let s = format!("{n:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Positions of the columns to show when `active` is the selected group:
/// columns without a group are always shown; a grouped column only when its
/// group is active; with no active group ("All") every column is shown.
pub fn visible_columns(groups: &[Option<ColumnGroup>], active: Option<&str>) -> Vec<usize> {
    groups
        .iter()
        .enumerate()
        .filter(|(_, g)| match g {
            None => true,
            Some(group) => active.is_none() || active == Some(group.id),
        })
        .map(|(i, _)| i)
        .collect()
}

/// The distinct groups in order of first appearance.
pub fn distinct_groups(groups: &[Option<ColumnGroup>]) -> Vec<ColumnGroup> {
    let mut out: Vec<ColumnGroup> = Vec::new();
    for g in groups.iter().flatten() {
        if !out.contains(g) {
            out.push(*g);
        }
    }
    out
}

/// `left` offset in px for each column: sticky columns stack from the left
/// edge in the order they appear; others get `None`. All sticky columns must
/// come first (a sticky column after a scrolling one would overlap it).
pub fn sticky_offsets(widths: &[u32], sticky: &[bool]) -> Vec<Option<u32>> {
    let mut left = 0;
    widths
        .iter()
        .zip(sticky)
        .map(|(w, s)| {
            s.then(|| {
                let at = left;
                left += w;
                at
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMBAT: ColumnGroup = ColumnGroup {
        id: "combat",
        label: "Combat",
    };
    const ECON: ColumnGroup = ColumnGroup {
        id: "economy",
        label: "Economy",
    };

    #[test]
    fn ungrouped_columns_are_always_visible() {
        let g = [None, Some(COMBAT), Some(ECON)];
        assert_eq!(visible_columns(&g, Some("combat")), [0, 1]);
        assert_eq!(visible_columns(&g, Some("economy")), [0, 2]);
    }

    #[test]
    fn no_active_group_shows_all_columns() {
        let g = [None, Some(COMBAT), Some(ECON)];
        assert_eq!(visible_columns(&g, None), [0, 1, 2]);
    }

    #[test]
    fn an_unknown_active_group_shows_only_ungrouped_columns() {
        let g = [None, Some(COMBAT)];
        assert_eq!(visible_columns(&g, Some("nope")), [0]);
    }

    #[test]
    fn distinct_groups_keep_first_appearance_order() {
        let g = [None, Some(ECON), Some(COMBAT), Some(ECON), None];
        assert_eq!(distinct_groups(&g), [ECON, COMBAT]);
        assert!(distinct_groups(&[None, None]).is_empty());
    }

    #[test]
    fn sticky_columns_stack_from_the_left_edge() {
        assert_eq!(
            sticky_offsets(&[40, 200, 80], &[true, true, false]),
            [Some(0), Some(40), None]
        );
        assert_eq!(sticky_offsets(&[40, 200], &[false, false]), [None, None]);
        assert!(sticky_offsets(&[], &[]).is_empty());
    }
}

#[cfg(test)]
mod number_tests {
    use super::format_number;

    #[test]
    fn whole_numbers_have_no_decimals() {
        assert_eq!(format_number(12.0), "12");
        assert_eq!(format_number(0.0), "0");
        assert_eq!(format_number(-3.0), "-3");
    }

    #[test]
    fn fractions_keep_at_most_two_decimals_without_trailing_zeros() {
        assert_eq!(format_number(1.5), "1.5");
        assert_eq!(format_number(1.25), "1.25");
        assert_eq!(format_number(1.2), "1.2");
        assert_eq!(format_number(0.333333), "0.33");
    }

    #[test]
    fn not_a_number_is_a_dash() {
        assert_eq!(format_number(f64::NAN), "–");
        assert_eq!(format_number(f64::INFINITY), "–");
    }
}
