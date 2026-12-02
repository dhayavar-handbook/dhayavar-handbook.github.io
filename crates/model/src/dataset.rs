//! The whole game dataset and its binary encoding.

use crate::actors::{Actor, Droplist};
use crate::conditions::Condition;
use crate::ids::IconId;
use crate::items::{Item, ItemCategory};
use crate::maps::{MapGroup, MapMeta, Segment};
use crate::quests::Quest;
use crate::search::SearchIndex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Dataset {
    pub items: Vec<Item>,
    pub categories: Vec<ItemCategory>,
    pub actors: Vec<Actor>,
    pub conditions: Vec<Condition>,
    pub droplists: Vec<Droplist>,
    pub quests: Vec<Quest>,
    pub maps: Vec<MapMeta>,
    pub segments: Vec<Segment>,
    pub groups: Vec<MapGroup>,
    /// Icon name to sprite sheet cell (BTreeMap keeps the encoding deterministic).
    pub icons: BTreeMap<IconId, (u16, u16)>,
    pub search: SearchIndex,
    pub version: String,
}

impl Dataset {
    pub fn to_bytes(&self) -> Vec<u8> {
        postcard::to_allocvec(self).expect("serializing a Dataset to memory cannot fail")
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Dataset, postcard::Error> {
        postcard::from_bytes(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::{ActorKind, ShopEntry};
    use crate::ids::*;
    use crate::quests::{QuestGraph, StageNode};

    fn actor(max_hp: u32, attack_chance: u32) -> Actor {
        Actor {
            id: "a".into(),
            name: "A".into(),
            icon: None,
            max_hp,
            max_ap: 10,
            attack_chance,
            attack_cost: 10,
            damage_min: 0,
            damage_max: 0,
            block_chance: 0,
            damage_resistance: 0,
            critical_chance: 0,
            critical_multiplier: 1.0,
            move_cost: 10,
            exp: 0,
            unique: false,
            faction: String::new(),
            hit_effects: vec![],
            droplist: None,
            shop: vec![ShopEntry { item: ItemIdx(0), price: 5, sell: 0 }],
            locations: vec![MapIdx(0)],
            quests: vec![],
            can_turn_hostile: vec![],
        }
    }

    #[test]
    fn actor_kind_is_monster_iff_has_combat_stats() {
        assert_eq!(actor(10, 50).kind(), ActorKind::Monster);
        assert_eq!(actor(10, 0).kind(), ActorKind::Monster);
        assert_eq!(actor(0, 50).kind(), ActorKind::Monster);
        assert_eq!(actor(0, 0).kind(), ActorKind::Npc);
    }

    #[test]
    fn dataset_roundtrips_through_postcard() {
        let mut ds = Dataset { version: "1.2.3".into(), ..Default::default() };
        ds.actors.push(actor(7, 3));
        ds.icons.insert("sword".into(), (1, 2));
        ds.search.push(EntityKind::Monster, 0, "Wolf");
        ds.quests.push(Quest {
            id: "q".into(),
            name: "Q".into(),
            show_in_log: true,
            stages: vec![],
            graph: QuestGraph {
                nodes: vec![StageNode {
                    progress: 10,
                    text: "t".into(),
                    xp: 5,
                    finishes: true,
                    set_by: vec![],
                    needs: vec![],
                }],
                edges: vec![(0, 0)],
            },
            starts_with: Some(ActorIdx(0)),
        });
        let back = Dataset::from_bytes(&ds.to_bytes()).unwrap();
        assert_eq!(back, ds);
    }

    #[test]
    fn from_bytes_rejects_garbage() {
        assert!(Dataset::from_bytes(&[0xff, 0xff, 0xff]).is_err());
    }
}
