//! Quests, their stages, and the stage graph.

use crate::ids::{ActorIdx, ItemIdx, QuestIdx};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuestStage {
    pub progress: u32,
    pub text: String,
    pub xp: u32,
    pub finishes: bool,
}

/// What sets a quest stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetBy {
    /// Actor whose conversation sets the stage, if any.
    pub actor: Option<ActorIdx>,
    /// Conversation phrase id.
    pub phrase: String,
}

/// What is required to continue past a stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Need {
    Item { item: ItemIdx, qty: u32 },
    Quest { quest: QuestIdx, progress: u32 },
    Gold(u32),
    Skill { skill: String, level: u32 },
    Other(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageNode {
    pub progress: u32,
    pub text: String,
    pub xp: u32,
    pub finishes: bool,
    pub set_by: Vec<SetBy>,
    pub needs: Vec<Need>,
}

/// Stage graph; edges are `(from, to)` indices into `nodes`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestGraph {
    pub nodes: Vec<StageNode>,
    pub edges: Vec<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Quest {
    pub id: String,
    pub name: String,
    pub show_in_log: bool,
    pub stages: Vec<QuestStage>,
    pub graph: QuestGraph,
    pub starts_with: Option<ActorIdx>,
}
