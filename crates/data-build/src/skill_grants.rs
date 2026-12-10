//! The conversation rewards that raise a skill (`skillIncrease`).
//!
//! The game adds one level for each such reward (`ConversationController.
//! addSkillReward`) whatever its `value` says, and some have no `value`. The
//! level costs no skill point, so a calculator build may hold it, but only
//! when its owner says they did this interaction: each reward is one
//! [`SkillGrant`] with an id the build can name.

use crate::conversation::Conversations;
use crate::raw::RawGame;
use dhayavar_model::{Dataset, SkillGrant};
use std::collections::HashMap;

/// Every `skillIncrease` reward of the game's phrases, in load order. Needs the
/// linked actors (for the givers).
pub fn build(raw: &RawGame, ds: &Dataset) -> Vec<SkillGrant> {
    let mut scratch = Vec::new(); // the other stages report conversation warnings
    let cx = Conversations::new(raw, ds, &mut scratch);
    let mut grants = Vec::new();
    for (i, phrase) in cx.phrases.iter().enumerate() {
        let skills: Vec<&str> = phrase
            .rewards
            .iter()
            .filter(|r| r.reward_type == "skillIncrease")
            .filter_map(|r| r.reward_id.as_deref())
            .collect();
        let mut seen: HashMap<&str, u32> = HashMap::new();
        for &skill in &skills {
            let n = seen.entry(skill).or_insert(0);
            *n += 1;
            // the phrase id alone when it raises one skill once; otherwise name the skill (and the repeat)
            let mut id = if skills.len() == 1 { phrase.id.clone() } else { format!("{}:{skill}", phrase.id) };
            if *n > 1 {
                id = format!("{id}#{n}");
            }
            grants.push(SkillGrant { id, skill: skill.to_string(), givers: cx.reached_by[i].clone() });
        }
    }
    grants
}
