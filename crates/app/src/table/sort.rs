//! Sorting a table by one column.

use std::cmp::Ordering;

/// What a column sorts by for one row.
#[derive(Debug, Clone, PartialEq)]
pub enum SortKey {
    Num(f64),
    Text(String),
    /// No value (a blank cell): always sorts last, in either direction.
    Missing,
}

impl SortKey {
    /// Text key that ignores case.
    pub fn text(s: &str) -> Self {
        SortKey::Text(s.to_lowercase())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Asc,
    Desc,
}

/// The column being sorted (index into the columns) and the direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortState {
    pub column: usize,
    pub dir: Dir,
}

/// The sort after the header of `clicked` is clicked: a new column starts
/// ascending; the same column goes ascending, descending, then back to the
/// table's own order.
pub fn next_sort(current: Option<SortState>, clicked: usize) -> Option<SortState> {
    match current {
        Some(SortState {
            column,
            dir: Dir::Asc,
        }) if column == clicked => Some(SortState {
            column,
            dir: Dir::Desc,
        }),
        Some(SortState {
            column,
            dir: Dir::Desc,
        }) if column == clicked => None,
        _ => Some(SortState {
            column: clicked,
            dir: Dir::Asc,
        }),
    }
}

/// Reorders `indices` (positions into `keys`) by `keys` in direction `dir`.
/// Stable: rows with equal keys keep their order. Missing keys go last in
/// both directions; numbers sort before text if a column mixes them; NaN
/// counts as missing.
pub fn sort_indices(mut indices: Vec<usize>, keys: &[SortKey], dir: Dir) -> Vec<usize> {
    indices.sort_by(|&a, &b| {
        let (ka, kb) = (keys.get(a), keys.get(b));
        match (is_missing(ka), is_missing(kb)) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => {
                let order = compare(ka.unwrap(), kb.unwrap());
                if dir == Dir::Desc {
                    order.reverse()
                } else {
                    order
                }
            }
        }
    });
    indices
}

/// A key with nothing to sort by: absent, `Missing`, or a NaN.
fn is_missing(key: Option<&SortKey>) -> bool {
    match key {
        None | Some(SortKey::Missing) => true,
        Some(SortKey::Num(n)) => n.is_nan(),
        Some(SortKey::Text(_)) => false,
    }
}

/// Order of two present keys: numbers by value, text by text, numbers
/// before text.
fn compare(a: &SortKey, b: &SortKey) -> Ordering {
    match (a, b) {
        (SortKey::Num(x), SortKey::Num(y)) => x.total_cmp(y),
        (SortKey::Text(x), SortKey::Text(y)) => x.cmp(y),
        (SortKey::Num(_), _) => Ordering::Less,
        (_, SortKey::Num(_)) => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(column: usize, dir: Dir) -> Option<SortState> {
        Some(SortState { column, dir })
    }

    #[test]
    fn clicking_cycles_ascending_descending_unsorted() {
        let a = next_sort(None, 2);
        assert_eq!(a, s(2, Dir::Asc));
        let d = next_sort(a, 2);
        assert_eq!(d, s(2, Dir::Desc));
        assert_eq!(next_sort(d, 2), None);
    }

    #[test]
    fn clicking_another_column_starts_ascending() {
        assert_eq!(next_sort(s(2, Dir::Desc), 0), s(0, Dir::Asc));
    }

    fn nums(v: &[f64]) -> Vec<SortKey> {
        v.iter().map(|n| SortKey::Num(*n)).collect()
    }

    #[test]
    fn numbers_sort_numerically_not_as_text() {
        let keys = nums(&[10.0, 9.0, 100.0]);
        assert_eq!(sort_indices(vec![0, 1, 2], &keys, Dir::Asc), [1, 0, 2]);
        assert_eq!(sort_indices(vec![0, 1, 2], &keys, Dir::Desc), [2, 0, 1]);
    }

    #[test]
    fn text_ignores_case() {
        let keys = [
            SortKey::text("banana"),
            SortKey::text("Apple"),
            SortKey::text("cherry"),
        ];
        assert_eq!(sort_indices(vec![0, 1, 2], &keys, Dir::Asc), [1, 0, 2]);
    }

    #[test]
    fn equal_keys_keep_their_order_in_both_directions() {
        let keys = nums(&[1.0, 2.0, 1.0, 2.0]);
        assert_eq!(
            sort_indices(vec![0, 1, 2, 3], &keys, Dir::Asc),
            [0, 2, 1, 3]
        );
        assert_eq!(
            sort_indices(vec![0, 1, 2, 3], &keys, Dir::Desc),
            [1, 3, 0, 2]
        );
    }

    #[test]
    fn missing_and_nan_go_last_whichever_way() {
        let keys = [
            SortKey::Num(2.0),
            SortKey::Missing,
            SortKey::Num(f64::NAN),
            SortKey::Num(1.0),
        ];
        assert_eq!(
            sort_indices(vec![0, 1, 2, 3], &keys, Dir::Asc),
            [3, 0, 1, 2]
        );
        assert_eq!(
            sort_indices(vec![0, 1, 2, 3], &keys, Dir::Desc),
            [0, 3, 1, 2]
        );
    }

    #[test]
    fn only_the_given_indices_are_sorted() {
        // A filtered view: rows 1 and 3 only.
        let keys = nums(&[5.0, 3.0, 1.0, 2.0]);
        assert_eq!(sort_indices(vec![1, 3], &keys, Dir::Asc), [3, 1]);
    }

    #[test]
    fn mixed_numbers_and_text_do_not_panic() {
        let keys = [SortKey::text("b"), SortKey::Num(1.0), SortKey::text("a")];
        assert_eq!(sort_indices(vec![0, 1, 2], &keys, Dir::Asc), [1, 2, 0]);
    }
}
