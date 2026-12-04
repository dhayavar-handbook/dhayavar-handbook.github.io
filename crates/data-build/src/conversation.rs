//! Conversation phrases as a graph, and the walk of each actor's conversation.
//!
//! A phrase is shown with its rewards applied; each reply leads to the phrase
//! named by `nextPhraseID`, or ends the conversation with a one-letter code
//! (`X` leave, `F` fight, `S` shop, `R` remove the NPC). A reply is offered
//! only while its requirements are met. `switchToNPC` on a phrase hands the
//! conversation to another actor (or to nobody with `none`) from that phrase on.
//!
//! An actor's conversation is everything reachable from its `phraseID` through
//! replies. Map scripts, signs and key areas start phrases too (see
//! [`crate::tmx::conversation_objects`]).

use crate::raw::{RawGame, RawPhrase, RawReply, RawRequirement};
use crate::warnings::Warning;
use dhayavar_model::{ActorIdx, Dataset};
use std::collections::{BTreeSet, HashMap};

/// The reply target that starts a fight.
const FIGHT: &str = "F";

/// One-letter reply targets are commands, not phrases.
pub fn is_command(next: &str) -> bool {
    next.len() == 1 && next.as_bytes()[0].is_ascii_uppercase()
}

/// A requirement, borrowed from a reply or a key area.
#[derive(Debug, Clone, Copy)]
pub struct Req<'a> {
    pub kind: &'a str,
    pub id: &'a str,
    pub value: i64,
    pub negate: bool,
}

impl<'a> Req<'a> {
    pub fn new(r: &'a RawRequirement) -> Self {
        Req {
            kind: &r.require_type,
            id: r.require_id.as_deref().unwrap_or_default(),
            value: r.value.unwrap_or(0),
            negate: r.negate.unwrap_or(false),
        }
    }

    /// Reads a requirement that is met when this one is not.
    pub fn inverted(self) -> Self {
        Req { negate: !self.negate, ..self }
    }

    /// The quest stage this requirement needs the player to have, if it is a
    /// non-negated `questProgress` / `questLatestProgress`.
    pub fn quest_stage(&self) -> Option<(&'a str, i64)> {
        let quest = matches!(self.kind, "questProgress" | "questLatestProgress");
        (quest && !self.negate).then_some((self.id, self.value))
    }
}

/// The conversation graph of a game, with every actor's conversation walked.
pub struct Conversations<'a> {
    /// Phrases after deduplication (the last copy of an id wins, at its position).
    pub phrases: Vec<&'a RawPhrase>,
    pub index: HashMap<&'a str, usize>,
    /// Root phrase of each actor, parallel to `Dataset::actors`.
    pub roots: Vec<Option<usize>>,
    /// Phrases each actor's conversation reaches (sorted), parallel to `Dataset::actors`.
    pub reach: Vec<Vec<usize>>,
    /// Actors whose conversation reaches each phrase (sorted), parallel to `phrases`.
    pub reached_by: Vec<Vec<ActorIdx>>,
    /// Fights each actor's conversation can start: the phrase with the `F`
    /// reply and the actor speaking there (`None`: nobody, after `switchToNPC: none`).
    pub fights: Vec<Vec<(usize, Option<ActorIdx>)>>,
}

impl<'a> Conversations<'a> {
    /// Indexes the phrases and walks every actor's conversation. Replies to a
    /// missing phrase and unknown `switchToNPC` actors become warnings.
    pub fn new(raw: &'a RawGame, ds: &Dataset, warnings: &mut Vec<Warning>) -> Self {
        let mut index: HashMap<&str, usize> = HashMap::new();
        let mut phrases: Vec<&RawPhrase> = Vec::new();
        let last: HashMap<&str, usize> = raw.phrases.iter().enumerate().map(|(i, p)| (p.id.as_str(), i)).collect();
        for (i, p) in raw.phrases.iter().enumerate() {
            if last[p.id.as_str()] == i {
                index.insert(&p.id, phrases.len());
                phrases.push(p);
            }
        }

        let actor_index: HashMap<&str, ActorIdx> =
            ds.actors.iter().enumerate().map(|(i, a)| (a.id.as_str(), ActorIdx(i as u32))).collect();
        let phrase_ids: HashMap<&str, &str> = raw
            .monsters
            .iter()
            .filter_map(|m| m.phrase_id.as_deref().filter(|p| !p.is_empty()).map(|p| (m.id.as_str(), p)))
            .collect();

        let unresolved = |warnings: &mut Vec<Warning>, from: &str, to_kind: &'static str, to: &str| {
            warnings.push(Warning::UnresolvedRef {
                from_kind: "phrase",
                from_id: from.to_string(),
                to_kind,
                to_id: to.to_string(),
            })
        };
        let mut speaker_change: Vec<Option<Option<ActorIdx>>> = Vec::with_capacity(phrases.len());
        for p in &phrases {
            for r in &p.replies {
                if let Some(next) = r.next_phrase_id.as_deref().filter(|n| !n.is_empty() && !is_command(n)) {
                    if !index.contains_key(next) {
                        unresolved(warnings, &p.id, "phrase", next);
                    }
                }
            }
            speaker_change.push(match p.switch_to_npc.as_deref().filter(|s| !s.is_empty()) {
                None => None,
                Some("none") => Some(None),
                Some(id) => {
                    let found = actor_index.get(id).copied();
                    if found.is_none() {
                        unresolved(warnings, &p.id, "monster", id);
                    }
                    Some(found)
                }
            });
        }

        let mut cx = Conversations {
            roots: Vec::with_capacity(ds.actors.len()),
            reach: Vec::with_capacity(ds.actors.len()),
            reached_by: vec![Vec::new(); phrases.len()],
            fights: Vec::with_capacity(ds.actors.len()),
            phrases,
            index,
        };
        for (i, a) in ds.actors.iter().enumerate() {
            let actor = ActorIdx(i as u32);
            let root = phrase_ids.get(a.id.as_str()).and_then(|p| {
                let found = cx.index.get(p).copied();
                if found.is_none() {
                    warnings.push(Warning::UnresolvedRef {
                        from_kind: "monster",
                        from_id: a.id.clone(),
                        to_kind: "phrase",
                        to_id: p.to_string(),
                    });
                }
                found
            });
            let (reach, fights) = match root {
                Some(r) => cx.walk(r, actor, &speaker_change),
                None => (Vec::new(), Vec::new()),
            };
            for &p in &reach {
                cx.reached_by[p].push(actor);
            }
            cx.roots.push(root);
            cx.reach.push(reach);
            cx.fights.push(fights);
        }
        cx
    }

    /// The replies of a phrase that can be taken. A phrase without message is
    /// a selector: the game takes its first reply whose requirements are met,
    /// so replies after one without requirements are never taken.
    pub fn live_replies(&self, p: usize) -> &'a [RawReply] {
        let phrase = self.phrases[p];
        let all = phrase.replies.as_slice();
        if phrase.message.is_some() {
            return all;
        }
        match all.iter().position(|r| r.requires.is_empty()) {
            Some(i) => &all[..=i],
            None => all,
        }
    }

    /// True if the conversation can stop at this phrase without a fight: no
    /// reply to take, or a reply that leaves, opens a shop or does anything
    /// but fight.
    pub fn can_end_peacefully(&self, p: usize) -> bool {
        let replies = self.live_replies(p);
        replies.is_empty()
            || replies.iter().any(|r| {
                r.next_phrase_id.as_deref().filter(|n| !n.is_empty()).map_or(true, |n| is_command(n) && n != FIGHT)
            })
    }

    /// Phrase index a reply leads to, if it leads to a known phrase.
    pub fn next(&self, reply: &RawReply) -> Option<usize> {
        self.index.get(reply.next_phrase_id.as_deref()?).copied()
    }

    /// Walks a conversation from `root` with `actor` speaking: the phrases it
    /// reaches (sorted) and the fights it can start. States are (phrase,
    /// speaker) pairs, each visited once, so cycles end.
    fn walk(
        &self,
        root: usize,
        actor: ActorIdx,
        speaker_change: &[Option<Option<ActorIdx>>],
    ) -> (Vec<usize>, Vec<(usize, Option<ActorIdx>)>) {
        let mut seen: BTreeSet<(usize, Option<ActorIdx>)> = BTreeSet::new();
        let mut reach = BTreeSet::new();
        let mut fights = BTreeSet::new();
        let mut stack = vec![(root, Some(actor))];
        while let Some((p, before)) = stack.pop() {
            if !seen.insert((p, before)) {
                continue;
            }
            reach.insert(p);
            let speaker = speaker_change[p].unwrap_or(before);
            for r in self.live_replies(p) {
                if r.next_phrase_id.as_deref() == Some(FIGHT) {
                    fights.insert((p, speaker));
                } else if let Some(next) = self.next(r) {
                    stack.push((next, speaker));
                }
            }
        }
        (reach.into_iter().collect(), fights.into_iter().collect())
    }
}
