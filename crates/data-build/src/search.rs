//! The prebuilt global-search index (palette and home search), stored in the
//! core blob so the first search needs no indexing pass.
//!
//! Entries, in this order: items, monsters and NPCs (one pass over actors,
//! split by [`Actor::kind`]), conditions, quests, maps. Records with an empty
//! name are left out. Ranking is [`SearchIndex::query`]'s.

use dhayavar_model::*;

/// One entry per named item, actor, condition, quest and map; `idx` is the
/// position in the owning `Dataset` vector.
pub fn build(ds: &Dataset) -> SearchIndex {
    let mut s = SearchIndex::default();
    let mut add = |kind, i: usize, name: &str| {
        if !name.trim().is_empty() {
            s.push(kind, i as u32, name);
        }
    };
    for (i, x) in ds.items.iter().enumerate() {
        add(EntityKind::Item, i, &x.name);
    }
    for (i, a) in ds.actors.iter().enumerate() {
        let kind = match a.kind() {
            ActorKind::Monster => EntityKind::Monster,
            ActorKind::Npc => EntityKind::Npc,
        };
        add(kind, i, &a.name);
    }
    for (i, c) in ds.conditions.iter().enumerate() {
        add(EntityKind::Condition, i, &c.name);
    }
    for (i, q) in ds.quests.iter().enumerate().filter(|(_, q)| q.show_in_log) {
        add(EntityKind::Quest, i, &q.name);
    }
    for (i, m) in ds.maps.iter().enumerate() {
        add(EntityKind::Map, i, &m.name);
    }
    s
}
