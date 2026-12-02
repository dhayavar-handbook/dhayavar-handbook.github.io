//! Items and item categories.

use crate::conditions::EffectSet;
use crate::ids::{ActorIdx, DroplistIdx, IconId, QuestIdx};
use serde::{Deserialize, Serialize};

/// Item category (weapon, armor, potion, ...).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemCategory {
    pub id: String,
    pub name: String,
    /// Inventory slot for equippable categories.
    pub inventory_slot: Option<String>,
    pub size: String,
    pub action_type: String,
}

/// An actor whose droplist can drop an item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DropRef {
    pub actor: ActorIdx,
    pub droplist: DroplistIdx,
    /// Percent chance (0-100).
    pub chance: f32,
    pub qty_min: u32,
    pub qty_max: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub icon: Option<IconId>,
    pub description: String,
    pub category: String,
    /// Game price before the merchant markup: the file's `baseMarketCost` for manual
    /// prices, otherwise computed by `game_logic::cost::item_cost`.
    pub base_price: u32,
    /// The item's category equips in the weapon slot (weapons use other cost formulas).
    pub is_weapon: bool,
    pub display_type: String,
    pub has_manual_price: bool,
    pub effects: EffectSet,
    pub dropped_by: Vec<DropRef>,
    pub sold_by: Vec<ActorIdx>,
    /// Quests that reward this item, with the actor that gives it.
    pub given_by_quests: Vec<(QuestIdx, ActorIdx)>,
}
