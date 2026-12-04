//! Monsters and NPCs share one record type.

use crate::conditions::Effect;
use crate::ids::{ActorIdx, DroplistIdx, IconId, ItemIdx, MapIdx, QuestIdx};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActorKind {
    Monster,
    Npc,
}

/// One entry of a droplist.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DropEntry {
    pub item: ItemIdx,
    /// Percent chance (0-100).
    pub chance: f32,
    pub qty_min: u32,
    pub qty_max: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Droplist {
    pub id: String,
    pub entries: Vec<DropEntry>,
}

/// Effects of a monster, by trigger.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ActorEffects {
    /// When it hits you.
    pub hit: Option<Effect>,
    /// When you hit it.
    pub hit_received: Option<Effect>,
    /// When it dies.
    pub death: Option<Effect>,
}

/// An item sold by an NPC. `sell` is computed after loading.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShopEntry {
    pub item: ItemIdx,
    pub price: u32,
    pub sell: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Actor {
    pub id: String,
    pub name: String,
    pub icon: Option<IconId>,
    pub max_hp: u32,
    pub max_ap: u32,
    pub attack_chance: u32,
    pub attack_cost: u32,
    pub damage_min: u32,
    pub damage_max: u32,
    pub block_chance: u32,
    pub damage_resistance: u32,
    pub critical_chance: u32,
    pub critical_multiplier: f32,
    pub move_cost: u32,
    pub exp: u32,
    pub unique: bool,
    pub faction: String,
    /// Game `monsterClass` (`humanoid`, `insect`, ...); empty if unset.
    pub monster_class: String,
    pub effects: ActorEffects,
    pub droplist: Option<DroplistIdx>,
    pub shop: Vec<ShopEntry>,
    pub locations: Vec<MapIdx>,
    pub quests: Vec<QuestIdx>,
    /// Monsters this NPC can turn into when made hostile.
    pub can_turn_hostile: Vec<ActorIdx>,
    /// A monster entry whose conversation can end without a fight: a person
    /// the game codes as a monster so it can be fought (Unzel, Vacor). The
    /// site lists it with the NPCs; its fighting stats stay on the monster page.
    pub friendly: bool,
}

impl Actor {
    /// Listed with the NPCs: no combat stats, or a [`friendly`](Self::friendly) monster.
    pub fn is_person(&self) -> bool {
        self.kind() == ActorKind::Npc || self.friendly
    }

    /// Monster iff it has any combat stats.
    pub fn kind(&self) -> ActorKind {
        if self.max_hp > 0 || self.attack_chance > 0 {
            ActorKind::Monster
        } else {
            ActorKind::Npc
        }
    }
}
