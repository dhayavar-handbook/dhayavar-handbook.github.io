//! Raw structs mirroring the game's JSON files.
//!
//! Only fields the later pipeline stages use are declared; unknown fields are
//! ignored and every field is optional (`#[serde(default)]`). Numbers are read
//! leniently: the game files sometimes quote them (`"chance":"50"`).

use crate::warnings::Warning;
use serde::{Deserialize, Deserializer};

/// Lenient scalar deserializers: accept a JSON number or a quoted string.
mod lenient {
    use super::*;

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Scalar {
        Num(f64),
        Str(String),
    }

    pub fn f64_opt<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
        match Option::<Scalar>::deserialize(d)? {
            None => Ok(None),
            Some(Scalar::Num(n)) => Ok(Some(n)),
            Some(Scalar::Str(s)) => s.trim().parse().map(Some).map_err(serde::de::Error::custom),
        }
    }

    pub fn i64_opt<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
        Ok(f64_opt(d)?.map(|n| n as i64))
    }

    pub fn string_opt<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
        Ok(match Option::<Scalar>::deserialize(d)? {
            None => None,
            Some(Scalar::Str(s)) => Some(s),
            Some(Scalar::Num(n)) if n.fract() == 0.0 => Some((n as i64).to_string()),
            Some(Scalar::Num(n)) => Some(n.to_string()),
        })
    }
}

/// A record with an id and a loader-assigned source file.
pub trait Sourced {
    fn id(&self) -> &str;
    fn source(&self) -> &str;
    fn set_source(&mut self, source: String);
}

macro_rules! sourced {
    ($($t:ty),*) => {$(
        impl Sourced for $t {
            fn id(&self) -> &str { &self.id }
            fn source(&self) -> &str { &self.source }
            fn set_source(&mut self, source: String) { self.source = source; }
        }
    )*};
}
sourced!(RawItemCategory, RawItem, RawActorCondition, RawMonster, RawDroplist, RawPhrase, RawQuest);

/// An inclusive `{min, max}` range. A bare number reads as `min == max`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RawRange {
    pub min: f64,
    pub max: f64,
}

impl<'de> Deserialize<'de> for RawRange {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Shape {
            Num(f64),
            Obj {
                #[serde(default)]
                min: f64,
                #[serde(default)]
                max: f64,
            },
        }
        Ok(match Shape::deserialize(d)? {
            Shape::Num(n) => RawRange { min: n, max: n },
            Shape::Obj { min, max } => RawRange { min, max },
        })
    }
}

/// A condition applied by an effect (`conditionsSource`, `conditionsTarget`, `addedConditions`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RawCondApply {
    pub condition: String,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub magnitude: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub duration: Option<f64>,
    /// Kept as written: a percentage like `"50"` or a ratio like `"1/10"`.
    #[serde(deserialize_with = "lenient::string_opt")]
    pub chance: Option<String>,
}

/// One effect block (`equipEffect`, `hitEffect`, `abilityEffect`, `roundEffect`, ...).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RawEffect {
    #[serde(deserialize_with = "lenient::f64_opt")]
    #[serde(rename = "increaseMaxHP")]
    pub increase_max_hp: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    #[serde(rename = "increaseMaxAP")]
    pub increase_max_ap: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub increase_attack_chance: Option<f64>,
    pub increase_attack_damage: Option<RawRange>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub increase_attack_cost: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub increase_move_cost: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub increase_use_item_cost: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub increase_reequip_cost: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub increase_block_chance: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub increase_damage_resistance: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub increase_critical_skill: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub set_critical_multiplier: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub set_non_weapon_damage_modifier: Option<f64>,
    #[serde(rename = "increaseCurrentHP")]
    pub increase_current_hp: Option<RawRange>,
    #[serde(rename = "increaseCurrentAP")]
    pub increase_current_ap: Option<RawRange>,
    #[serde(rename = "increaseAttackerCurrentHP")]
    pub increase_attacker_current_hp: Option<RawRange>,
    #[serde(rename = "increaseAttackerCurrentAP")]
    pub increase_attacker_current_ap: Option<RawRange>,
    #[serde(rename = "visualEffectID")]
    pub visual_effect_id: Option<String>,
    pub conditions_source: Vec<RawCondApply>,
    pub conditions_target: Vec<RawCondApply>,
    pub added_conditions: Vec<RawCondApply>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RawItemCategory {
    /// File the record came from, relative to `res` (for example `raw/itemlist_v069.json`).
    /// Not part of the JSON; filled in by the loader.
    #[serde(skip)]
    pub source: String,
    pub id: String,
    pub name: String,
    pub action_type: Option<String>,
    pub size: Option<String>,
    pub inventory_slot: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RawItem {
    /// File the record came from, relative to `res` (for example `raw/itemlist_v069.json`).
    /// Not part of the JSON; filled in by the loader.
    #[serde(skip)]
    pub source: String,
    pub id: String,
    pub name: String,
    #[serde(rename = "iconID")]
    pub icon_id: Option<String>,
    pub description: Option<String>,
    pub category: String,
    pub displaytype: Option<String>,
    #[serde(deserialize_with = "lenient::i64_opt")]
    pub has_manual_price: Option<i64>,
    #[serde(deserialize_with = "lenient::i64_opt")]
    pub base_market_cost: Option<i64>,
    pub equip_effect: Option<RawEffect>,
    pub use_effect: Option<RawEffect>,
    pub hit_effect: Option<RawEffect>,
    pub hit_received_effect: Option<RawEffect>,
    pub kill_effect: Option<RawEffect>,
    pub miss_effect: Option<RawEffect>,
    pub miss_received_effect: Option<RawEffect>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RawActorCondition {
    /// File the record came from, relative to `res` (for example `raw/itemlist_v069.json`).
    /// Not part of the JSON; filled in by the loader.
    #[serde(skip)]
    pub source: String,
    pub id: String,
    pub name: String,
    #[serde(rename = "iconID")]
    pub icon_id: Option<String>,
    pub description: Option<String>,
    pub category: Option<String>,
    #[serde(deserialize_with = "lenient::i64_opt")]
    pub is_positive: Option<i64>,
    #[serde(deserialize_with = "lenient::i64_opt")]
    pub is_stacking: Option<i64>,
    pub ability_effect: Option<RawEffect>,
    pub round_effect: Option<RawEffect>,
    pub full_round_effect: Option<RawEffect>,
}

/// A monster or NPC entry from a `monsterlist_*` file (both share one format).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RawMonster {
    /// File the record came from, relative to `res` (for example `raw/itemlist_v069.json`).
    /// Not part of the JSON; filled in by the loader.
    #[serde(skip)]
    pub source: String,
    pub id: String,
    pub name: String,
    #[serde(rename = "iconID")]
    pub icon_id: Option<String>,
    #[serde(rename = "maxHP", deserialize_with = "lenient::f64_opt")]
    pub max_hp: Option<f64>,
    #[serde(rename = "maxAP", deserialize_with = "lenient::f64_opt")]
    pub max_ap: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub move_cost: Option<f64>,
    pub monster_class: Option<String>,
    pub attack_damage: Option<RawRange>,
    pub spawn_group: Option<String>,
    #[serde(rename = "droplistID")]
    pub droplist_id: Option<String>,
    #[serde(rename = "phraseID")]
    pub phrase_id: Option<String>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub attack_cost: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub attack_chance: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub critical_skill: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub critical_multiplier: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub block_chance: Option<f64>,
    #[serde(deserialize_with = "lenient::f64_opt")]
    pub damage_resistance: Option<f64>,
    #[serde(deserialize_with = "lenient::i64_opt")]
    pub unique: Option<i64>,
    pub faction: Option<String>,
    pub movement_aggression_type: Option<String>,
    pub hit_effect: Option<RawEffect>,
    pub hit_received_effect: Option<RawEffect>,
    pub death_effect: Option<RawEffect>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RawDropEntry {
    #[serde(rename = "itemID")]
    pub item_id: String,
    /// Kept as written (percentage or ratio string).
    #[serde(deserialize_with = "lenient::string_opt")]
    pub chance: Option<String>,
    pub quantity: Option<RawRange>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RawDroplist {
    /// File the record came from, relative to `res` (for example `raw/itemlist_v069.json`).
    /// Not part of the JSON; filled in by the loader.
    #[serde(skip)]
    pub source: String,
    pub id: String,
    pub items: Vec<RawDropEntry>,
}

/// A condition on a conversation reply.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RawRequirement {
    pub require_type: String,
    #[serde(rename = "requireID", deserialize_with = "lenient::string_opt")]
    pub require_id: Option<String>,
    #[serde(deserialize_with = "lenient::i64_opt")]
    pub value: Option<i64>,
    pub negate: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RawReply {
    pub text: Option<String>,
    #[serde(rename = "nextPhraseID")]
    pub next_phrase_id: Option<String>,
    pub requires: Vec<RawRequirement>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RawReward {
    pub reward_type: String,
    #[serde(rename = "rewardID", deserialize_with = "lenient::string_opt")]
    pub reward_id: Option<String>,
    #[serde(deserialize_with = "lenient::i64_opt")]
    pub value: Option<i64>,
    pub map_name: Option<String>,
}

/// One conversation phrase (`conversationlist_*` entries).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RawPhrase {
    /// File the record came from, relative to `res` (for example `raw/itemlist_v069.json`).
    /// Not part of the JSON; filled in by the loader.
    #[serde(skip)]
    pub source: String,
    pub id: String,
    pub message: Option<String>,
    #[serde(rename = "switchToNPC")]
    pub switch_to_npc: Option<String>,
    pub replies: Vec<RawReply>,
    pub rewards: Vec<RawReward>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RawQuestStage {
    #[serde(deserialize_with = "lenient::i64_opt")]
    pub progress: Option<i64>,
    pub log_text: Option<String>,
    #[serde(deserialize_with = "lenient::i64_opt")]
    pub reward_experience: Option<i64>,
    #[serde(deserialize_with = "lenient::i64_opt")]
    pub finishes_quest: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RawQuest {
    /// File the record came from, relative to `res` (for example `raw/itemlist_v069.json`).
    /// Not part of the JSON; filled in by the loader.
    #[serde(skip)]
    pub source: String,
    pub id: String,
    pub name: Option<String>,
    #[serde(deserialize_with = "lenient::i64_opt")]
    pub show_in_log: Option<i64>,
    pub stages: Vec<RawQuestStage>,
}

/// A `.tmx` map file kept as text (parsed by a later stage).
#[derive(Debug, Clone)]
pub struct RawMapFile {
    /// Map id: the resource name without `@xml/` (for example `crossglen`).
    pub id: String,
    pub xml: String,
}

/// Everything loaded from a game checkout, in file order, duplicates kept.
#[derive(Debug, Clone, Default)]
pub struct RawGame {
    pub item_categories: Vec<RawItemCategory>,
    pub items: Vec<RawItem>,
    pub actor_conditions: Vec<RawActorCondition>,
    pub monsters: Vec<RawMonster>,
    pub droplists: Vec<RawDroplist>,
    /// Conversation phrases (`loadresource_conversationlists`).
    pub phrases: Vec<RawPhrase>,
    pub quests: Vec<RawQuest>,
    /// `xml/worldmap.xml` as text.
    pub worldmap_xml: String,
    pub maps: Vec<RawMapFile>,
    /// Non-fatal findings from loading (currently duplicate ids).
    pub warnings: Vec<Warning>,
}
