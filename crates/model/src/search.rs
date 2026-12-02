//! Prebuilt name index for global search.

use crate::ids::EntityKind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchEntry {
    pub kind: EntityKind,
    pub idx: u32,
    /// Lowercased name, used for matching.
    pub lower: String,
    /// Name as displayed.
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hit {
    pub kind: EntityKind,
    pub idx: u32,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SearchIndex {
    pub entries: Vec<SearchEntry>,
}

impl SearchIndex {
    /// Add an entity; the lowercase form is derived from `name`.
    pub fn push(&mut self, kind: EntityKind, idx: u32, name: &str) {
        self.entries.push(SearchEntry { kind, idx, lower: name.to_lowercase(), name: name.to_string() });
    }

    /// Case-insensitive search, at most `limit` hits: names starting with the
    /// query first, then names containing it; within each group shorter
    /// names (in characters) first, then entry order. A blank query returns
    /// nothing.
    ///
    /// One pass over the prelowered names; only matches are collected (as
    /// small sort keys) and only the returned hits clone their name.
    pub fn query(&self, q: &str, limit: usize) -> Vec<Hit> {
        let q = q.trim().to_lowercase();
        if q.is_empty() || limit == 0 {
            return Vec::new();
        }
        // (group, length, position): unique per entry, so the order is total.
        let mut found: Vec<(u8, u32, u32)> = Vec::new();
        for (i, e) in self.entries.iter().enumerate() {
            let group = if e.lower.starts_with(&q) {
                0
            } else if e.lower.contains(&q) {
                1
            } else {
                continue;
            };
            found.push((group, e.name.chars().count() as u32, i as u32));
        }
        if found.len() > limit {
            found.select_nth_unstable(limit - 1);
            found.truncate(limit);
        }
        found.sort_unstable();
        found
            .into_iter()
            .map(|(_, _, i)| {
                let e = &self.entries[i as usize];
                Hit { kind: e.kind, idx: e.idx, name: e.name.clone() }
            })
            .collect()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index() -> SearchIndex {
        let mut s = SearchIndex::default();
        s.push(EntityKind::Item, 0, "Iron Sword");
        s.push(EntityKind::Monster, 1, "Swordsman");
        s.push(EntityKind::Quest, 2, "Sword of Dhayavar");
        s.push(EntityKind::Npc, 3, "Wolf");
        s
    }

    #[test]
    fn prefix_matches_rank_before_substring_matches() {
        let names: Vec<String> = index().query("sword", 10).into_iter().map(|h| h.name).collect();
        assert_eq!(names, ["Swordsman", "Sword of Dhayavar", "Iron Sword"]);
        let names: Vec<String> = index().query("sw", 10).into_iter().map(|h| h.name).collect();
        assert_eq!(names, ["Swordsman", "Sword of Dhayavar", "Iron Sword"]);
    }

    #[test]
    fn within_a_group_shorter_names_come_first_then_index_order() {
        let mut s = SearchIndex::default();
        s.push(EntityKind::Item, 0, "Ring of the wolf");
        s.push(EntityKind::Item, 1, "Ring of wolves");
        s.push(EntityKind::Item, 2, "Ring");
        s.push(EntityKind::Map, 3, "Bring");
        s.push(EntityKind::Monster, 4, "Ring guard");
        s.push(EntityKind::Npc, 5, "Ring guard");
        let hits: Vec<(String, u32)> = s.query("ring", 10).into_iter().map(|h| (h.name, h.idx)).collect();
        let want = [("Ring", 2), ("Ring guard", 4), ("Ring guard", 5), ("Ring of wolves", 1), ("Ring of the wolf", 0), ("Bring", 3)];
        assert_eq!(hits, want.map(|(n, i)| (n.to_string(), i)));
    }

    #[test]
    fn matching_is_case_insensitive_and_keeps_kind_and_idx() {
        let hits = index().query("WOLF", 10);
        assert_eq!(hits, [Hit { kind: EntityKind::Npc, idx: 3, name: "Wolf".into() }]);
    }

    #[test]
    fn limit_truncates_and_blank_or_unmatched_query_is_empty() {
        assert_eq!(index().query("sword", 2).len(), 2);
        assert!(index().query("  ", 10).is_empty());
        assert!(index().query("zzz", 10).is_empty());
    }
}
