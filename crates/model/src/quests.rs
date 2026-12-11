//! Quests, their stages, and the stage graph.

use crate::ids::{ActorIdx, ItemIdx, MapIdx, QuestIdx};
use serde::{Deserialize, Serialize};

/// A stage of a quest. Its log text is in the `text` blob
/// ([`TextBlob::stage_text`]), not in the core dataset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuestStage {
    pub progress: u32,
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

/// Something the player must have (or have done) to reach a stage, besides
/// its predecessor stages: requirements met on the way through the
/// conversation that sets the stage.
///
/// Variants are only appended (postcard encodes the variant index).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Need {
    /// Have (`inventoryKeep`, `wear`) or hand over (`inventoryRemove`, `wearRemove`) an item.
    Item { item: ItemIdx, qty: u32 },
    /// A stage of another quest.
    Quest { quest: QuestIdx, progress: u32 },
    Gold(u32),
    Skill { skill: String, level: u32 },
    Other(String),
    /// Have killed `count` of a monster.
    Kill { monster: ActorIdx, count: u32 },
}

/// A node of the stage graph; node `i` is stage `i` of the quest (its log
/// text is [`TextBlob::stage_text`] of the same index).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageNode {
    pub progress: u32,
    pub xp: u32,
    /// An END node: reaching this stage finishes the quest.
    pub finishes: bool,
    pub set_by: Vec<SetBy>,
    pub needs: Vec<Need>,
}

/// Stage graph; edges are `(from, to)` indices into `nodes`.
///
/// Nodes are the quest's stages in progress order; edges are sorted. A stage
/// without a recovered prerequisite simply has no incoming edge.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QuestGraph {
    pub nodes: Vec<StageNode>,
    pub edges: Vec<(u32, u32)>,
}

impl QuestGraph {
    /// The END nodes (stages that finish the quest), in node order. A quest
    /// can have several.
    pub fn endings(&self) -> impl Iterator<Item = &StageNode> {
        self.nodes.iter().filter(|n| n.finishes)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Quest {
    pub id: String,
    pub name: String,
    pub show_in_log: bool,
    pub stages: Vec<QuestStage>,
    pub graph: QuestGraph,
    /// The actor whose conversation sets the first stage; the lowest
    /// `ActorIdx` when several do.
    pub starts_with: Option<ActorIdx>,
}

/// Quest log text (the lazily loaded `text` blob): for each quest of
/// `Dataset::quests`, the log text of each stage, parallel to `Quest::stages`
/// (and to `QuestGraph::nodes`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TextBlob {
    pub quest_stages: Vec<Vec<String>>,
}

impl TextBlob {
    /// Log text of stage `stage` (an index into `Quest::stages`) of `quest`;
    /// empty if unknown.
    pub fn stage_text(&self, quest: QuestIdx, stage: usize) -> &str {
        self.quest_stages.get(quest.index()).and_then(|s| s.get(stage)).map_or("", String::as_str)
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        crate::blob::encode(crate::blob::BlobKind::Text, self)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<TextBlob, crate::blob::BlobError> {
        crate::blob::decode(crate::blob::BlobKind::Text, bytes)
    }
}

/// One interaction that raises a skill by one level without spending a skill
/// point: a conversation phrase with a `skillIncrease` reward. A build holds
/// such a level only if its owner says they went through this interaction, so
/// each one needs an id the build can name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillGrant {
    /// The phrase id (with `#2`, `#3` if one phrase raises the same skill more than once).
    pub id: String,
    /// The skill it raises (a game skill id such as `weaponProficiencyDagger`).
    pub skill: String,
    /// Actors whose conversation reaches the phrase; empty when only a map
    /// script, sign or key area starts it.
    pub givers: Vec<ActorIdx>,
    /// Maps whose script area starts a conversation that reaches the phrase
    /// (the places to look when `givers` is empty).
    pub places: Vec<MapIdx>,
    /// Rewards from different phrases that record the same quest progress
    /// (`<quest>=<value>`) are alternatives of one choice: the game offers
    /// them in one menu and the player takes one. `None` when the reward has
    /// no alternative.
    pub choice: Option<String>,
}

impl SkillGrant {
    /// The phrase this reward belongs to (the id without the `:skill` and `#n` suffixes).
    pub fn phrase(&self) -> &str {
        self.id.split([':', '#']).next().unwrap_or(&self.id)
    }

    /// Whether the player cannot take both: same choice, different phrases.
    pub fn excludes(&self, other: &SkillGrant) -> bool {
        self.choice.is_some() && self.choice == other.choice && self.phrase() != other.phrase()
    }
}
