//! The conversation rewards that raise a skill (`skillIncrease`).
//!
//! The game adds one level for each such reward (`ConversationController.
//! addSkillReward`) whatever its `value` says, and some have no `value`. The
//! level costs no skill point, so a calculator build may hold it, but only
//! when its owner says they did this interaction: each reward is one
//! [`SkillGrant`] with an id the build can name.

use crate::conversation::Conversations;
use crate::raw::RawGame;
use dhayavar_model::{Dataset, MapDetails, MapIdx, SkillGrant};
use std::collections::{HashMap, HashSet};

/// Every `skillIncrease` reward of the game's phrases, in load order. Needs the
/// linked actors (for the givers) and the map objects (for scripts that start
/// a conversation).
pub fn build(raw: &RawGame, ds: &Dataset, details: &MapDetails) -> Vec<SkillGrant> {
    let mut scratch = Vec::new(); // the other stages report conversation warnings
    let cx = Conversations::new(raw, ds, &mut scratch);

    // Phrases each map script reaches, by following the replies it can take.
    let mut script_reach: Vec<(MapIdx, HashSet<usize>)> = Vec::new();
    for (m, detail) in details.details.iter().enumerate() {
        for script in &detail.scripts {
            let Some(&root) = cx.index.get(script.name.as_str()) else { continue };
            let mut seen = HashSet::from([root]);
            let mut todo = vec![root];
            while let Some(p) = todo.pop() {
                for r in cx.live_replies(p) {
                    if let Some(n) = cx.next(r) {
                        if seen.insert(n) {
                            todo.push(n);
                        }
                    }
                }
            }
            script_reach.push((MapIdx(m as u32), seen));
        }
    }

    // The quest progress a phrase records, which tells alternatives of one choice apart.
    let progress = |p: usize| -> Vec<String> {
        cx.phrases[p]
            .rewards
            .iter()
            .filter(|r| r.reward_type == "questProgress")
            .filter_map(|r| Some(format!("{}={}", r.reward_id.as_deref()?, r.value?)))
            .collect()
    };
    let is_grant = |p: usize| cx.phrases[p].rewards.iter().any(|r| r.reward_type == "skillIncrease");
    let mut phrases_with: HashMap<String, HashSet<usize>> = HashMap::new();
    for p in (0..cx.phrases.len()).filter(|&p| is_grant(p)) {
        for key in progress(p) {
            phrases_with.entry(key).or_default().insert(p);
        }
    }

    let mut grants = Vec::new();
    for (i, phrase) in cx.phrases.iter().enumerate() {
        let skills: Vec<&str> = phrase
            .rewards
            .iter()
            .filter(|r| r.reward_type == "skillIncrease")
            .filter_map(|r| r.reward_id.as_deref())
            .collect();
        let choice = progress(i).into_iter().find(|k| phrases_with.get(k).is_some_and(|set| set.len() > 1));
        let mut places: Vec<MapIdx> = script_reach.iter().filter(|(_, set)| set.contains(&i)).map(|(m, _)| *m).collect();
        places.dedup();
        let mut seen: HashMap<&str, u32> = HashMap::new();
        for &skill in &skills {
            let n = seen.entry(skill).or_insert(0);
            *n += 1;
            // the phrase id alone when it raises one skill once; otherwise name the skill (and the repeat)
            let mut id = if skills.len() == 1 { phrase.id.clone() } else { format!("{}:{skill}", phrase.id) };
            if *n > 1 {
                id = format!("{id}#{n}");
            }
            grants.push(SkillGrant {
                id,
                skill: skill.to_string(),
                givers: cx.reached_by[i].clone(),
                places: places.clone(),
                choice: choice.clone(),
            });
        }
    }
    merge_routes(grants)
}

/// Two phrases of one choice that raise the same skill with the same givers are two routes to one
/// reward (Falothen teaches each weapon once, whichever way you came): keep the first as one grant.
fn merge_routes(grants: Vec<SkillGrant>) -> Vec<SkillGrant> {
    let mut merged: Vec<SkillGrant> = Vec::with_capacity(grants.len());
    for g in grants {
        let twin = if g.choice.is_none() { None } else {
            merged.iter_mut().find(|m| m.choice == g.choice && m.skill == g.skill && m.givers == g.givers && m.phrase() != g.phrase()) };
        match twin {
            Some(m) => {
                for p in g.places {
                    if !m.places.contains(&p) {
                        m.places.push(p);
                    }
                }
            }
            None => merged.push(g),
        }
    }
    merged
}
