//! The core game dataset and its binary encoding.
//!
//! The site data is split into three blobs (see [`crate::blob`]): this core
//! `Dataset` (everything the list pages need, loaded on first visit),
//! [`MapDetails`](crate::MapDetails) (objects of every map, loaded by the map
//! pages) and [`TextBlob`](crate::TextBlob) (quest log text, loaded by the
//! quest pages). Each decodes on its own.

use crate::actors::{Actor, Droplist};
use crate::blob::{self, BlobError, BlobKind};
use crate::conditions::Condition;
use crate::ids::{IconId, MapIdx};
use crate::items::{Item, ItemCategory};
use crate::maps::{MapGroup, MapMeta, Segment};
use crate::quests::{Quest, SkillGrant};
use crate::search::SearchIndex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Edge of one atlas cell in pixels (the game's tile size).
pub const ICON_CELL_PX: u32 = 32;

/// Width of the atlas image in cells (1024 px). Shared by the build tool that
/// lays the atlas out and the app that scales it for display.
pub const ATLAS_COLUMNS: u32 = 32;

/// Where an icon sits in the atlas, in cells of [`ICON_CELL_PX`] pixels.
/// Most icons are one cell; a few big monsters span 2x2 or 2x3 cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IconCell {
    /// Column and row of the top-left cell.
    pub x: u16,
    pub y: u16,
    /// Width and height in cells.
    pub w: u8,
    pub h: u8,
}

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
    /// Maps that are in no world-map segment (mostly interiors).
    pub unplaced_maps: Vec<MapIdx>,
    /// Icon id (`sheet:index`) to its cell in the atlas image (BTreeMap keeps
    /// the encoding deterministic). Icons missing from the game are absent.
    pub icons: BTreeMap<IconId, IconCell>,
    /// File name of the atlas image (content-hashed), empty if none was built.
    pub atlas: String,
    pub search: SearchIndex,
    /// Every conversation reward that raises a skill by one level, which costs
    /// no skill point (see [`SkillGrant`]).
    pub skill_grants: Vec<SkillGrant>,
    pub version: String,
}

impl Dataset {
    /// The core blob: header plus `postcard` payload (see [`crate::blob`]).
    pub fn to_bytes(&self) -> Vec<u8> {
        blob::encode(BlobKind::Core, self)
    }

    /// Decodes a core blob; any bad input is an error, never a panic.
    pub fn from_bytes(bytes: &[u8]) -> Result<Dataset, BlobError> {
        blob::decode(BlobKind::Core, bytes)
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
            friendly: false,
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
        ds.icons.insert("sword".into(), IconCell { x: 1, y: 2, w: 1, h: 1 });
        ds.atlas = "atlas.0123.png".into();
        ds.search.push(EntityKind::Monster, 0, "Wolf");
        ds.quests.push(Quest {
            id: "q".into(),
            name: "Q".into(),
            show_in_log: true,
            stages: vec![],
            graph: QuestGraph {
                nodes: vec![StageNode {
                    progress: 10,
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
            attacker_ap_min: -4,
            attacker_ap_max: -3,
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

    fn sample() -> Dataset {
        let mut ds = Dataset { version: "1.2.3".into(), ..Default::default() };
        ds.actors.push(actor(7, 3));
        ds.items.push(populated_item());
        ds.conditions.push(populated_condition());
        ds.search.push(EntityKind::Item, 0, "Rapier of lifesteal");
        ds
    }

    #[test]
    fn every_truncation_of_a_blob_is_an_error_not_a_panic() {
        let bytes = sample().to_bytes();
        for len in 0..bytes.len() {
            assert!(Dataset::from_bytes(&bytes[..len]).is_err(), "prefix of {len} bytes decoded");
        }
        assert_eq!(Dataset::from_bytes(&bytes), Ok(sample()));
    }

    #[test]
    fn garbage_after_a_valid_header_is_an_error_not_a_panic() {
        let header = &sample().to_bytes()[..crate::blob::HEADER_LEN];
        // Deterministic pseudo-random payloads (xorshift), including huge length prefixes.
        let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
        for round in 0..2000 {
            let mut bytes = header.to_vec();
            for _ in 0..(round % 97) {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                bytes.push(state as u8);
            }
            let _ = Dataset::from_bytes(&bytes);
            let _ = crate::MapDetails::from_bytes(&bytes);
            let _ = crate::TextBlob::from_bytes(&bytes);
        }
        let mut huge = header.to_vec();
        huge.extend_from_slice(&[0xff, 0xff, 0xff, 0xff, 0x0f]);
        assert!(Dataset::from_bytes(&huge).is_err());
    }

    #[test]
    fn map_and_text_blobs_roundtrip_and_are_not_core() {
        let maps = crate::MapDetails { details: vec![crate::MapDetail { width: 3, ..Default::default() }] };
        let text = crate::TextBlob { quest_stages: vec![vec!["Find Andor.".into()]] };
        assert_eq!(crate::MapDetails::from_bytes(&maps.to_bytes()), Ok(maps.clone()));
        assert_eq!(crate::TextBlob::from_bytes(&text.to_bytes()), Ok(text.clone()));
        assert_eq!(text.stage_text(QuestIdx(0), 0), "Find Andor.");
        assert_eq!(text.stage_text(QuestIdx(3), 0), "");
        assert!(matches!(Dataset::from_bytes(&maps.to_bytes()), Err(crate::BlobError::WrongKind { .. })));
    }
}
