//! Actor conditions and the effect sets that apply them.

use crate::ids::{ActorIdx, CondIdx, IconId, ItemIdx};
use serde::{Deserialize, Serialize};

/// A condition applied by an effect, with magnitude and duration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CondApply {
    pub condition: CondIdx,
    pub magnitude: i32,
    /// Duration in turns; 0 means no explicit duration (permanent while equipped).
    pub duration: u32,
    /// Percent chance to apply (0-100).
    pub chance: f32,
}

/// Flat stat changes shared by effects and conditions.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatChanges {
    pub max_hp: i32,
    pub max_ap: i32,
    pub attack_chance: i32,
    pub attack_cost: i32,
    pub damage_min: i32,
    pub damage_max: i32,
    pub block_chance: i32,
    pub damage_resistance: i32,
    pub critical_chance: i32,
    pub critical_multiplier: f32,
    pub move_cost: i32,
    pub use_cost: i32,
    pub reequip_cost: i32,
}

/// One effect block (what happens at a given trigger).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    pub stats: StatChanges,
    pub hp_min: i32,
    pub hp_max: i32,
    pub ap_min: i32,
    pub ap_max: i32,
    pub conditions_source: Vec<CondApply>,
    pub conditions_target: Vec<CondApply>,
}

/// Effects grouped by trigger.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EffectSet {
    pub equip: Option<Effect>,
    pub hit: Option<Effect>,
    pub hit_received: Option<Effect>,
    pub kill: Option<Effect>,
    pub use_: Option<Effect>,
}

/// Where a condition comes from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AppliedBy {
    ItemEquip(ItemIdx),
    ItemHit(ItemIdx),
    ItemHitReceived(ItemIdx),
    ItemKill(ItemIdx),
    ItemUse(ItemIdx),
    Actor(ActorIdx),
}

/// An actor condition (buff, debuff, damage over time, ...).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Condition {
    pub id: String,
    pub name: String,
    pub icon: Option<IconId>,
    pub description: String,
    pub stackable: bool,
    pub positive: bool,
    pub is_immunity: bool,
    pub effect: Effect,
    /// Per-round stat changes (damage over time and similar).
    pub round_effect: Effect,
    pub applied_by: Vec<AppliedBy>,
}
