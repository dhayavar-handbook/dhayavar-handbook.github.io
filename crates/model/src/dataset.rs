//! The whole game dataset and its binary encoding.

use crate::actors::{Actor, Droplist};
use crate::conditions::Condition;
use crate::ids::{ActorIdx, IconId, MapIdx};
use crate::items::{Item, ItemCategory};
use crate::maps::{MapDetail, MapGroup, MapMeta, Segment};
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
    /// Objects of each map, parallel to `maps` (split into a lazy blob later).
    pub map_details: Vec<MapDetail>,
    /// Maps that are in no world-map segment (mostly interiors).
    pub unplaced_maps: Vec<MapIdx>,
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

    /// Monsters a `spawnAll` conversation reward brings in: the actors of every
    /// spawn zone named `area_name` on the map `map_id` (zone names are
    /// compared exactly). Empty if the map or zone is unknown or no actor
    /// belongs to the zone's spawn group. Sorted, without duplicates.
    pub fn spawn_area_monsters(&self, map_id: &str, area_name: &str) -> Vec<ActorIdx> {
        let Some(i) = self.maps.iter().position(|m| m.id == map_id) else { return Vec::new() };
        let Some(detail) = self.map_details.get(i) else { return Vec::new() };
        let mut out: Vec<ActorIdx> =
            detail.spawns.iter().filter(|z| z.name == area_name).flat_map(|z| z.actors.iter().copied()).collect();
        out.sort();
        out.dedup();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::{ActorEffects, ActorKind, ShopEntry};
    use crate::conditions::*;
    use crate::items::DropRef;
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
            monster_class: String::new(),
            effects: ActorEffects::default(),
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
        ds.items.push(populated_item());
        ds.conditions.push(populated_condition());
        let back = Dataset::from_bytes(&ds.to_bytes()).unwrap();
        assert_eq!(back, ds);
    }

    fn populated_effect() -> Effect {
        Effect {
            stats: StatChanges {
                max_hp: 5,
                damage_min: 1,
                damage_max: 6,
                critical_multiplier: 1.5,
                non_weapon_damage_modifier: 131,
                ..Default::default()
            },
            hp_min: -3,
            hp_max: 3,
            ap_min: 1,
            ap_max: 2,
            attacker_hp_min: -2,
            attacker_hp_max: -1,
            conditions_source: vec![CondApply { condition: CondIdx(0), magnitude: MAGNITUDE_REMOVE_ALL, duration: 0, chance: 100.0 }],
            conditions_target: vec![CondApply { condition: CondIdx(0), magnitude: 1, duration: 5, chance: 0.01 }],
        }
    }

    fn populated_item() -> Item {
        Item {
            id: "rapier_lifesteal".into(),
            name: "Rapier of lifesteal".into(),
            icon: Some("items_weapons:71".into()),
            description: "d".into(),
            category: "rapier".into(),
            base_price: 120,
            is_weapon: true,
            display_type: "legendary".into(),
            has_manual_price: true,
            effects: EffectSet {
                equip: Some(populated_effect()),
                hit: Some(Effect::default()),
                hit_received: None,
                kill: Some(populated_effect()),
                use_: None,
            },
            dropped_by: vec![DropRef { actor: ActorIdx(0), droplist: DroplistIdx(1), chance: 12.5, qty_min: 1, qty_max: 3 }],
            sold_by: vec![ActorIdx(0)],
            given_by_quests: vec![(QuestIdx(0), ActorIdx(0))],
        }
    }

    fn populated_condition() -> Condition {
        let applied = |by, trigger, aim, magnitude, duration| AppliedBy { by, trigger, aim, chance: 33.3, magnitude, duration };
        Condition {
            id: "bleeding_wound".into(),
            name: "Bleeding wound".into(),
            icon: Some("actorconditions_1:30".into()),
            description: String::new(),
            category: "blood".into(),
            stackable: true,
            positive: false,
            effect: populated_effect(),
            round_effect: Effect { hp_min: -1, hp_max: -1, ..Default::default() },
            full_round_effect: Effect::default(),
            applied_by: vec![
                applied(Applier::Item(ItemIdx(0)), Trigger::Hit, Aim::Target, 1, 5),
                applied(Applier::Actor(ActorIdx(0)), Trigger::HitReceived, Aim::Source, 2, 1),
                applied(Applier::Actor(ActorIdx(0)), Trigger::Death, Aim::Source, 1, 1),
                applied(Applier::Item(ItemIdx(0)), Trigger::Equip, Aim::Source, MAGNITUDE_REMOVE_ALL, 0),
            ],
            cured_by: vec![
                applied(Applier::Item(ItemIdx(0)), Trigger::Use, Aim::Source, MAGNITUDE_REMOVE_ALL, 0),
                applied(Applier::Item(ItemIdx(0)), Trigger::Kill, Aim::Source, 0, 0),
            ],
        }
    }

    #[test]
    fn from_bytes_rejects_garbage() {
        assert!(Dataset::from_bytes(&[0xff, 0xff, 0xff]).is_err());
    }
}
