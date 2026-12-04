//! What conversations do to actors and the player: which monsters an actor's
//! conversation can bring into a fight (`Actor::can_turn_hostile`) and the
//! conditions phrases apply (`Condition::applied_by` / `cured_by`).
//!
//! # Hostility
//!
//! An actor's conversation links a monster entry when
//!
//! * it reaches a fight reply (`F`) with that monster speaking: the actor
//!   itself, or another actor after a `switchToNPC` (Leta's conversation
//!   hands over to the Dark spirit before the fight). A speaker without
//!   combat stats has no monster entry: nothing is linked and a
//!   [`Warning::HostileWithoutStats`] is reported;
//! * it reaches a `spawnAll` reward whose spawn area brings in the same
//!   character as a monster that fights (the dealer who starts the tavern
//!   brawl, the snake master who drops the act): same display name, combat
//!   stats, and no conversation or one whose own conversation reaches a fight
//!   with itself speaking. Other spawns are quest events, not the actor turning
//!   hostile (a giant snake appearing on a quest step, a guard that moves
//!   elsewhere), and are not linked.
//!
//! The rules (counting a `switchToNPC` speaker, and only fighting spawned
//! monsters) were accepted in the task 5 review; the same-name condition on
//! spawns was added after the owner found quest spawns listed as hostility.

use crate::conversation::Conversations;
use crate::pipeline::Built;
use crate::quests::index_by_id;
use crate::warnings::Warning;
use dhayavar_model::*;
use std::collections::BTreeSet;

/// The game's `ActorCondition.MAGNITUDE_REMOVE_ALL` as a reward value.
const REMOVE_ALL: i64 = MAGNITUDE_REMOVE_ALL as i64;

pub fn link(cx: &Conversations, built: &mut Built, warnings: &mut Vec<Warning>) {
    link_hostility(cx, built, warnings);
    link_conditions(cx, &mut built.core, warnings);
}

/// Two actors are the same character when their display names match.
fn names_match(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

fn link_hostility(cx: &Conversations, ds: &mut Built, warnings: &mut Vec<Warning>) {
    let is_monster = |a: ActorIdx| ds.actors[a.index()].kind() == ActorKind::Monster;
    // A monster fights if it has no conversation or its own conversation fights with itself speaking.
    let fights = |a: ActorIdx| {
        is_monster(a) && (cx.roots[a.index()].is_none() || cx.fights[a.index()].iter().any(|&(_, s)| s == Some(a)))
    };
    let mut without_stats = BTreeSet::new();
    let mut hostile: Vec<Vec<ActorIdx>> = Vec::with_capacity(ds.actors.len());
    for a in 0..ds.actors.len() {
        let mut links = BTreeSet::new();
        for &(phrase, speaker) in &cx.fights[a] {
            let Some(s) = speaker else { continue };
            if is_monster(s) {
                links.insert(s);
            } else {
                without_stats.insert((s, phrase));
            }
        }
        for &p in &cx.reach[a] {
            for r in cx.phrases[p].rewards.iter().filter(|r| r.reward_type == "spawnAll") {
                let (Some(map), Some(area)) = (r.map_name.as_deref(), r.reward_id.as_deref()) else {
                    continue;
                };
                let same_name = |s: ActorIdx| names_match(&ds.actors[s.index()].name, &ds.actors[a].name);
                links.extend(ds.spawn_area_monsters(map, area).into_iter().filter(|&s| fights(s) && same_name(s)));
            }
        }
        hostile.push(links.into_iter().collect());
    }
    // A monster whose conversation can end without a fight is a person who
    // can be friendly (Unzel, Vacor); fighting is one way their talk can go.
    let friendly: Vec<bool> = (0..ds.actors.len())
        .map(|a| {
            let fights_somewhere = cx.fights[a].iter().any(|&(_, s)| s == Some(ActorIdx(a as u32)));
            is_monster(ActorIdx(a as u32)) && fights_somewhere && cx.reach[a].iter().any(|&p| cx.can_end_peacefully(p))
        })
        .collect();
    for ((actor, links), friendly) in ds.actors.iter_mut().zip(hostile).zip(friendly) {
        actor.can_turn_hostile = links;
        actor.friendly = friendly;
    }
    for (s, phrase) in without_stats {
        warnings.push(Warning::HostileWithoutStats {
            actor: ds.actors[s.index()].id.clone(),
            phrase: cx.phrases[phrase].id.clone(),
        });
    }
}

/// `actorCondition` rewards (magnitude 1, the value is the duration; -99
/// removes the condition) and `actorConditionImmunity` rewards (removal for
/// the given duration), as the game's `ConversationController` applies them.
/// One entry per actor whose conversation reaches the phrase, or one without
/// actor if none does (map scripts).
fn link_conditions(cx: &Conversations, ds: &mut Dataset, warnings: &mut Vec<Warning>) {
    let conditions = index_by_id(&ds.conditions, |c| &c.id, CondIdx);
    let mut found: Vec<(CondIdx, AppliedBy)> = Vec::new();
    for (p, phrase) in cx.phrases.iter().enumerate() {
        for r in &phrase.rewards {
            let value = r.value.unwrap_or(0);
            let (magnitude, duration) = match r.reward_type.as_str() {
                "actorCondition" if value == REMOVE_ALL => (MAGNITUDE_REMOVE_ALL, 0),
                "actorCondition" => (1, value),
                "actorConditionImmunity" => (MAGNITUDE_REMOVE_ALL, value),
                _ => continue,
            };
            let id = r.reward_id.as_deref().unwrap_or_default();
            let Some(&condition) = conditions.get(id) else {
                warnings.push(Warning::UnresolvedRef {
                    from_kind: "phrase",
                    from_id: phrase.id.clone(),
                    to_kind: "actor_condition",
                    to_id: id.to_string(),
                });
                continue;
            };
            let actors: Vec<Option<ActorIdx>> = match cx.reached_by[p].as_slice() {
                [] => vec![None],
                list => list.iter().copied().map(Some).collect(),
            };
            for actor in actors {
                let entry = AppliedBy {
                    by: Applier::Dialogue { actor, phrase: phrase.id.clone() },
                    trigger: Trigger::Dialogue,
                    aim: Aim::Target,
                    chance: 100.0,
                    magnitude,
                    duration: duration.max(0) as u32,
                };
                found.push((condition, entry));
            }
        }
    }
    for (cond, entry) in found {
        let c = &mut ds.conditions[cond.index()];
        if entry.is_cure() {
            c.cured_by.push(entry);
        } else {
            c.applied_by.push(entry);
        }
    }
}
