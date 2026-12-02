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

    /// Case-insensitive search: prefix matches first, then substring matches,
    /// each group in index order. A blank query returns nothing.
    pub fn query(&self, q: &str, limit: usize) -> Vec<Hit> {
        let q = q.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let hit = |e: &SearchEntry| Hit { kind: e.kind, idx: e.idx, name: e.name.clone() };
        let prefix = self.entries.iter().filter(|e| e.lower.starts_with(&q));
        let infix = self.entries.iter().filter(|e| !e.lower.starts_with(&q) && e.lower.contains(&q));
        prefix.chain(infix).take(limit).map(hit).collect()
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
