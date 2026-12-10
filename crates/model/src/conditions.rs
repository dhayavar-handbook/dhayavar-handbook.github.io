//! Actor conditions and the effect sets that apply them.

use crate::ids::{ActorIdx, CondIdx, IconId, ItemIdx};
use serde::{Deserialize, Serialize};

/// The game's `MAGNITUDE_REMOVE_ALL`: an entry with this magnitude removes the
/// condition (or, with a duration or while equipped, grants immunity to it).
/// It is also the game's default when an entry has no magnitude.
pub const MAGNITUDE_REMOVE_ALL: i32 = -99;

/// A condition applied by an effect, with magnitude and duration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CondApply {
    pub condition: CondIdx,
    /// Stack count; [`MAGNITUDE_REMOVE_ALL`] (or 0) means "clears".
    pub magnitude: i32,
    /// Duration in rounds; 0 means no explicit duration (permanent while equipped).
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
    /// Percent damage modifier for non-weapon attacks (`setNonWeaponDamageModifier`).
    pub non_weapon_damage_modifier: i32,
    pub move_cost: i32,
    pub use_cost: i32,
    pub reequip_cost: i32,
}

/// One effect block (what happens at a given trigger).
///
/// `conditions_source` go to the actor owning the effect (the wearer or user
/// of an item, the monster itself); for an item's equip effect they hold the
/// game's `addedConditions`. `conditions_target` go to the opponent.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    pub stats: StatChanges,
    pub hp_min: i32,
    pub hp_max: i32,
    pub ap_min: i32,
    pub ap_max: i32,
    /// HP change of the attacker (on hit received).
    pub attacker_hp_min: i32,
    pub attacker_hp_max: i32,
    /// AP change of the attacker (on hit received).
    pub attacker_ap_min: i32,
    pub attacker_ap_max: i32,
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

/// When an effect fires.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trigger {
    /// While an item is equipped.
    Equip,
    /// When an item is used.
    Use,
    /// When the owner hits.
    Hit,
    /// When the owner is hit.
    HitReceived,
    /// When the owner (the wearer of an item) kills.
    Kill,
    /// When a monster dies.
    Death,
    /// When a conversation phrase (NPC dialogue or a map script) is shown.
    Dialogue,
}

/// Which list of the effect the condition came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aim {
    /// `conditionsSource` / `addedConditions`: the owner of the effect. For a
    /// monster's death effect the game hands these to the killer.
    Source,
    /// `conditionsTarget`: the opponent.
    Target,
}

/// The record whose effect applies a condition.
///
/// Variants are only appended (postcard encodes the variant index), so later
/// sources such as dialogue can be added without breaking older variants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Applier {
    Item(ItemIdx),
    Actor(ActorIdx),
    /// An `actorCondition` reward of a conversation phrase (trigger
    /// [`Trigger::Dialogue`], aim [`Aim::Target`]: the player). `actor` is
    /// an actor whose conversation reaches the phrase; `None` for phrases
    /// only map scripts reach. An `actorConditionImmunity` reward is stored
    /// in `cured_by` with the remove-all magnitude and the immunity's
    /// duration.
    Dialogue {
        actor: Option<ActorIdx>,
        phrase: String,
    },
}

/// One way a condition is applied (or cleared), seen from the condition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppliedBy {
    pub by: Applier,
    pub trigger: Trigger,
    pub aim: Aim,
    /// Percent chance (0-100).
    pub chance: f32,
    pub magnitude: i32,
    /// Duration in rounds; 0 means none.
    pub duration: u32,
}

impl AppliedBy {
    /// Removes the condition rather than adding stacks.
    pub fn is_removal(&self) -> bool {
        self.magnitude == MAGNITUDE_REMOVE_ALL || self.magnitude == 0
    }

    /// Grants immunity: a removal that lasts (a duration, or while equipped).
    pub fn is_immunity(&self) -> bool {
        self.is_removal() && (self.duration > 0 || self.trigger == Trigger::Equip)
    }

    /// Clears the condition once ("Cured by").
    pub fn is_cure(&self) -> bool {
        self.is_removal() && !self.is_immunity()
    }
}

/// An actor condition (buff, debuff, damage over time, ...).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Condition {
    pub id: String,
    pub name: String,
    pub icon: Option<IconId>,
    pub description: String,
    /// Game category (`spiritual`, `mental`, `physical`, `blood`).
    pub category: String,
    pub stackable: bool,
    pub positive: bool,
    pub effect: Effect,
    /// Per-round stat changes (damage over time and similar).
    pub round_effect: Effect,
    /// Changes applied on each full round (the game's `fullRoundEffect`).
    pub full_round_effect: Effect,
    /// Entries that add stacks or grant immunity (everything but cures).
    pub applied_by: Vec<AppliedBy>,
    /// Entries that clear the condition ([`AppliedBy::is_cure`]).
    pub cured_by: Vec<AppliedBy>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(trigger: Trigger, magnitude: i32, duration: u32) -> AppliedBy {
        AppliedBy { by: Applier::Item(ItemIdx(0)), trigger, aim: Aim::Source, chance: 100.0, magnitude, duration }
    }

    #[test]
    fn removal_without_duration_is_a_cure_and_lasting_removal_is_immunity() {
        assert!(entry(Trigger::Use, MAGNITUDE_REMOVE_ALL, 0).is_cure());
        assert!(entry(Trigger::Use, 0, 0).is_cure());
        assert!(entry(Trigger::Use, MAGNITUDE_REMOVE_ALL, 5).is_immunity());
        assert!(entry(Trigger::Equip, MAGNITUDE_REMOVE_ALL, 0).is_immunity());
        assert!(!entry(Trigger::Equip, MAGNITUDE_REMOVE_ALL, 0).is_cure());
        assert!(!entry(Trigger::Hit, 2, 3).is_removal());
    }
}
