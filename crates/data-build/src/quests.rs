//! The conversation stage: quest stage graphs, who sets each stage, the
//! quests an actor is involved in, items given via quests, and (through
//! [`crate::dialogue`]) hostility and conditions applied by dialogue.
//!
//! # How the stage graph is recovered
//!
//! The game has no explicit order of quest stages; stages are set by
//! `questProgress` rewards of conversation phrases. For every such reward
//! (stage B of quest q, in phrase P) the conversation graph is walked
//! *backwards* from P, breadth first, along everything that can lead to P:
//!
//! * replies (with their requirements),
//! * `spawnAll` rewards that spawn an actor whose conversation starts at the
//!   phrase (the spawned actor's conversation continues the chain),
//! * key areas on maps (a virtual entry carrying the key's requirement,
//!   inverted, since the game shows a key's phrase while its requirement is
//!   *not* met), and `activateMapObjectGroup` rewards that switch on an
//!   inactive object group holding the script, sign or key.
//!
//! Each branch of the walk stops at the nearest evidence of an earlier stage
//! of q, which gives an edge A -> B:
//!
//! * a requirement for stage A of q (`questProgress` or `questLatestProgress`,
//!   not negated) on the way, or
//! * an earlier phrase on the way that itself rewards stage A of q. If the
//!   way into that phrase requires a later stage R of q than A, the reward of
//!   A only sets an old stage again and R is the evidence instead.
//!
//! A phrase without message is a selector (the game takes its first reply
//! whose requirements are met), so a later reply also carries the inverse of
//! each earlier single requirement. A negated stage requirement on the way
//! rules that stage out: evidence for it further back is ignored, and ways
//! requiring it are impossible (unless a phrase in between removes it).
//!
//! Branches stop without evidence at conversation starts: the greeting of an
//! actor placed on a map from the start of the game, a script or sign of an
//! active object group, or a phrase nothing leads to. A start adds no edge,
//! only the earlier rewards in its own phrase.
//!
//! Stage values that are not declared in the quest (flags) are passed
//! through: A -> flag -> B becomes A -> B. Requirements that hold on *every*
//! way to the reward become [`Need`]s of B (items, gold, kills, skill levels,
//! stages of other quests); an optional detour (a trade loop back to a menu)
//! is not a need. Walks are breadth first with a visited set, so cycles end,
//! and are cut after [`MAX_CHAIN`] phrases.
//!
//! A stage of a quest shown in the log with no incoming edge and no stage of
//! another quest among its needs is reported as
//! [`Warning::StageWithoutPrerequisite`] (the quest's first stage excepted).

use crate::conversation::{Conversations, Req};
use crate::dialogue;
use crate::pipeline::Built;
use crate::raw::{RawGame, RawPhrase};
use crate::tmx::{self, ConversationObjects};
use crate::warnings::Warning;
use dhayavar_model::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Longest chain of phrases walked back from a stage reward (accepted in the
/// task 5 review). Walks cut here are reported as [`Warning::StageWalkCut`].
pub const MAX_CHAIN: usize = 40;

/// How many phrases away an item reward looks for the quest it belongs to.
pub const ITEM_QUEST_DISTANCE: usize = 6;

/// Item id the game treats as money in requirements.
const GOLD: &str = "gold";

/// A way into a phrase: from another phrase (reply, spawn or group
/// activation) or from the map (`from: None`, a key area).
struct Incoming<'a> {
    from: Option<usize>,
    requires: Vec<Req<'a>>,
}

/// Id-to-index lookups for the records conversations refer to.
struct Lookups<'a> {
    quests: HashMap<&'a str, QuestIdx>,
    items: HashMap<&'a str, ItemIdx>,
    actors: HashMap<&'a str, ActorIdx>,
    droplists: HashMap<&'a str, DroplistIdx>,
}

/// Id-to-index map of one dataset vector.
pub fn index_by_id<'a, T, I>(
    records: &'a [T],
    id: impl Fn(&'a T) -> &'a str,
    make: impl Fn(u32) -> I,
) -> HashMap<&'a str, I> {
    records.iter().enumerate().map(|(i, r)| (id(r), make(i as u32))).collect()
}

impl<'a> Lookups<'a> {
    fn new(ds: &'a Dataset) -> Self {
        Lookups {
            quests: index_by_id(&ds.quests, |q| &q.id, QuestIdx),
            items: index_by_id(&ds.items, |i| &i.id, ItemIdx),
            actors: index_by_id(&ds.actors, |a| &a.id, ActorIdx),
            droplists: index_by_id(&ds.droplists, |d| &d.id, DroplistIdx),
        }
    }

    /// A requirement as a [`Need`] of the stage it leads to, if it is one
    /// worth showing. `quest` is the quest being built (its own stages are
    /// edges, not needs).
    fn need(&self, r: &Req, quest: &str) -> Option<Need> {
        if r.negate {
            return None;
        }
        let count = r.value.max(1) as u32;
        match r.kind {
            "inventoryRemove" | "inventoryKeep" if r.id == GOLD => Some(Need::Gold(r.value.max(0) as u32)),
            "inventoryRemove" | "inventoryKeep" | "wear" | "wearRemove" => {
                // Unknown ids are item filters (categories of items); not shown.
                self.items.get(r.id).map(|&item| Need::Item { item, qty: count })
            }
            "killedMonster" => self.actors.get(r.id).map(|&monster| Need::Kill { monster, count }),
            "skillLevel" => Some(Need::Skill { skill: r.id.to_string(), level: r.value.max(0) as u32 }),
            _ => {
                let (q, progress) = r.quest_stage().filter(|(q, _)| *q != quest)?;
                let &quest = self.quests.get(q)?;
                Some(Need::Quest { quest, progress: progress.max(0) as u32 })
            }
        }
    }
}

/// Runs the conversation stage on a dataset with maps already linked.
pub fn build_graphs(raw: &RawGame, built: &mut Built) -> Vec<Warning> {
    let mut warnings = Vec::new();
    let cx = Conversations::new(raw, built, &mut warnings);
    let objects = map_objects(raw);
    let flow = Flow::new(&cx, built, &objects);
    let ds = &mut built.core;
    let lk = Lookups::new(ds);

    let found = walk_stage_rewards(&flow, &lk, &mut warnings);
    let graphs: Vec<(QuestGraph, Option<ActorIdx>)> =
        ds.quests.iter().enumerate().map(|(q, quest)| graph(quest, QuestIdx(q as u32), &found, &cx)).collect();
    let actor_quests = actor_quests(&cx, &lk, ds);
    let given = items_given(&flow, &lk, ds, &mut warnings);
    drop(lk);

    for (quest, (graph, starts_with)) in ds.quests.iter_mut().zip(graphs) {
        quest.graph = graph;
        quest.starts_with = starts_with;
    }
    for (actor, quests) in ds.actors.iter_mut().zip(actor_quests) {
        actor.quests = quests;
    }
    for (item, given) in ds.items.iter_mut().zip(given) {
        item.given_by_quests = given;
    }
    warn_stages_without_prerequisite(ds, &mut warnings);
    dialogue::link(&cx, built, &mut warnings);
    warnings
}

/// Conversation objects of every map (the last copy of a map id wins). Maps
/// that do not parse are skipped: the maps stage already reported them.
fn map_objects(raw: &RawGame) -> Vec<(&str, ConversationObjects)> {
    let mut out: Vec<(&str, ConversationObjects)> = Vec::new();
    let mut at: HashMap<&str, usize> = HashMap::new();
    for m in &raw.maps {
        let Ok(objects) = tmx::conversation_objects(&m.xml) else {
            continue;
        };
        match at.get(m.id.as_str()) {
            Some(&i) => out[i].1 = objects,
            None => {
                at.insert(&m.id, out.len());
                out.push((&m.id, objects));
            }
        }
    }
    out
}

/// How phrases follow each other, seen backwards: every way into each
/// phrase, and where conversations can start.
struct Flow<'c, 'a> {
    cx: &'c Conversations<'a>,
    /// Ways into each phrase, in a deterministic order.
    inc: Vec<Vec<Incoming<'a>>>,
    /// Phrases a conversation can start at without anything before it: the
    /// greeting of an actor placed on a map from the start of the game, a
    /// script or sign of an active object group, or a phrase nothing leads to.
    starts: Vec<bool>,
}

impl<'c, 'a> Flow<'c, 'a> {
    fn new(cx: &'c Conversations<'a>, ds: &Built, maps: &'a [(&'a str, ConversationObjects)]) -> Self {
        let n = cx.phrases.len();
        let mut inc: Vec<Vec<Incoming>> = (0..n).map(|_| Vec::new()).collect();
        let mut activations: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
        for (p, phrase) in cx.phrases.iter().enumerate() {
            // A phrase without message picks its first reply whose requirements
            // are met, so a later reply also means an earlier one was not
            // selectable: the inverse of an earlier single requirement holds
            // (`live_replies` already drops replies that can never be picked).
            let selector = phrase.message.is_none();
            let mut implied: Vec<Req> = Vec::new();
            for r in cx.live_replies(p) {
                if let Some(next) = cx.next(r) {
                    let requires = r.requires.iter().map(Req::new).chain(implied.iter().copied()).collect();
                    inc[next].push(Incoming { from: Some(p), requires });
                }
                if let (true, [only]) = (selector, r.requires.as_slice()) {
                    implied.push(Req::new(only).inverted());
                }
            }
            for reward in &phrase.rewards {
                let (Some(id), Some(map)) = (reward.reward_id.as_deref(), reward.map_name.as_deref()) else {
                    continue;
                };
                match reward.reward_type.as_str() {
                    "spawnAll" => {
                        for a in ds.spawn_area_monsters(map, id) {
                            if let Some(root) = cx.roots[a.index()] {
                                inc[root].push(Incoming { from: Some(p), requires: Vec::new() });
                            }
                        }
                    }
                    "activateMapObjectGroup" => activations.entry((map, id)).or_default().push(p),
                    _ => {}
                }
            }
        }

        let mut starts = vec![false; n];
        let map_index: HashMap<&str, usize> = ds.maps.iter().enumerate().map(|(i, m)| (m.id.as_str(), i)).collect();
        for (map, objects) in maps {
            for t in &objects.triggers {
                let Some(&p) = cx.index.get(t.phrase.as_str()) else {
                    continue;
                };
                let key: Vec<Req> = t.key.iter().map(|k| Req::new(k).inverted()).collect();
                if !t.group_active {
                    for &a in activations.get(&(*map, t.group.as_str())).into_iter().flatten() {
                        inc[p].push(Incoming { from: Some(a), requires: key.clone() });
                    }
                } else if key.is_empty() {
                    starts[p] = true;
                } else {
                    inc[p].push(Incoming { from: None, requires: key });
                }
            }
            // Actors in a zone that is active from the start are placed on the map.
            let Some(detail) = map_index.get(map).and_then(|&i| ds.map_details.details.get(i)) else {
                continue;
            };
            if detail.spawns.len() == objects.spawn_active.len() {
                for (zone, _) in detail.spawns.iter().zip(&objects.spawn_active).filter(|(_, &on)| on) {
                    for root in zone.actors.iter().filter_map(|a| cx.roots[a.index()]) {
                        starts[root] = true;
                    }
                }
            }
        }
        for (p, start) in starts.iter_mut().enumerate() {
            *start |= inc[p].is_empty();
        }
        Flow { cx, inc, starts }
    }
}

/// What the backward walks found, keyed by (quest, stage value).
#[derive(Default)]
struct Found {
    /// Stage value to the stage values found before it, per quest.
    preds: BTreeMap<QuestIdx, BTreeMap<i64, BTreeSet<i64>>>,
    /// Needs common to every way to the stage (see [`intersect`]).
    needs: HashMap<(QuestIdx, i64), Option<Vec<Need>>>,
    /// Phrases that set each stage, in phrase order.
    setters: HashMap<(QuestIdx, i64), Vec<usize>>,
}

fn push_unique<T: PartialEq>(list: &mut Vec<T>, x: T) {
    if !list.contains(&x) {
        list.push(x);
    }
}

/// Narrows `common` (`None`: no way seen yet) to the needs also met on `way`.
fn intersect(common: &mut Option<Vec<Need>>, way: Vec<Need>) {
    match common {
        None => *common = Some(way),
        Some(c) => c.retain(|n| way.contains(n)),
    }
}

/// `questProgress` rewards of a phrase as (quest id, value).
fn stage_rewards(p: &RawPhrase) -> impl Iterator<Item = (&str, i64)> {
    p.rewards
        .iter()
        .filter(|r| r.reward_type == "questProgress")
        .filter_map(|r| Some((r.reward_id.as_deref()?, r.value.unwrap_or(0))))
}

fn walk_stage_rewards(flow: &Flow, lk: &Lookups, warnings: &mut Vec<Warning>) -> Found {
    let mut found = Found::default();
    let mut walker = Walker::new(flow.cx.phrases.len());
    for (site, phrase) in flow.cx.phrases.iter().enumerate() {
        for (quest_id, stage) in stage_rewards(phrase) {
            let Some(&quest) = lk.quests.get(quest_id) else {
                warnings.push(Warning::UnresolvedRef {
                    from_kind: "phrase",
                    from_id: phrase.id.clone(),
                    to_kind: "quest",
                    to_id: quest_id.to_string(),
                });
                continue;
            };
            let key = (quest, stage);
            push_unique(found.setters.entry(key).or_default(), site);
            let (preds, needs, cut) = walker.walk_back(flow, lk, site, quest_id, stage);
            if cut {
                warnings.push(Warning::StageWalkCut {
                    quest: quest_id.to_string(),
                    progress: stage,
                    phrase: phrase.id.clone(),
                });
            }
            found.preds.entry(quest).or_default().entry(stage).or_default().extend(preds);
            if let Some(needs) = needs {
                intersect(found.needs.entry(key).or_default(), needs);
            }
        }
    }
    found
}

/// Scratch space of the backward walks, reused between walks.
struct Walker {
    walk: usize,
    /// `seen[p] == walk`: phrase `p` was reached in the current walk, and
    /// `ruled[p]` holds the sets of ruled-out stages it was examined with.
    seen: Vec<usize>,
    ruled: Vec<Vec<Vec<i64>>>,
}

/// A way into a phrase examined by a backward walk.
#[derive(Clone, Copy)]
enum Step {
    /// The way ends here: at evidence or at a map entry.
    End,
    /// The way goes on backwards from this phrase.
    On(usize),
}

impl Walker {
    fn new(n: usize) -> Self {
        Walker { walk: 0, seen: vec![0; n], ruled: vec![Vec::new(); n] }
    }

    /// Records that phrase `p` is examined with `ruled` (sorted) ruled out.
    /// False if it already was with a subset of `ruled`: that visit saw at
    /// least as much, so this one would add nothing. A phrase reached again
    /// with fewer stages ruled out is examined again, so the result does not
    /// depend on which way reached it first.
    fn visit(&mut self, p: usize, ruled: &[i64]) -> bool {
        if self.seen[p] != self.walk {
            self.seen[p] = self.walk;
            self.ruled[p].clear();
        }
        if self.ruled[p].iter().any(|old| old.iter().all(|v| ruled.contains(v))) {
            return false;
        }
        self.ruled[p].push(ruled.to_vec());
        true
    }

    /// The backward walk from one stage reward (see the module docs): the
    /// stage values found before it, the needs met on every way to it (`None`
    /// if no way ends within [`MAX_CHAIN`] phrases), and whether the walk
    /// was cut at [`MAX_CHAIN`] with ways still open.
    fn walk_back(
        &mut self,
        flow: &Flow,
        lk: &Lookups,
        site: usize,
        quest: &str,
        stage: i64,
    ) -> (BTreeSet<i64>, Option<Vec<Need>>, bool) {
        let same_quest = |reqs: &[Req]| -> Vec<i64> {
            reqs.iter().filter_map(|r| r.quest_stage()).filter(|(q, _)| *q == quest).map(|(_, v)| v).collect()
        };
        let ruled_out = |reqs: &[Req]| -> Vec<i64> {
            reqs.iter().filter(|r| r.negate && r.kind == "questProgress" && r.id == quest).map(|r| r.value).collect()
        };
        let mut preds = BTreeSet::new();
        // The ways examined, per phrase they lead into: (way index in `Flow::inc`, step).
        let mut steps: BTreeMap<usize, Vec<(usize, Step)>> = BTreeMap::new();
        let mut starts: BTreeSet<usize> = BTreeSet::new();

        self.walk += 1;
        self.visit(site, &[]);
        // Each entry: a phrase on a way to the reward, and the stages of the
        // quest the player must not have between there and the reward.
        let mut frontier: Vec<(usize, Vec<i64>)> = vec![(site, Vec::new())];
        for _ in 0..MAX_CHAIN {
            if frontier.is_empty() {
                break;
            }
            let mut next = Vec::new();
            for (p, ruled) in frontier {
                // Earlier rewards of the same quest on the way are evidence,
                // unless the way on from here rules the stage out.
                let earlier: Vec<i64> = if p == site {
                    Vec::new()
                } else {
                    stage_rewards(flow.cx.phrases[p])
                        .filter(|&(q, v)| q == quest && v != stage && !ruled.contains(&v))
                        .map(|(_, v)| v)
                        .collect()
                };
                if flow.starts[p] {
                    preds.extend(&earlier);
                    starts.insert(p);
                    continue;
                }
                for (i, e) in flow.inc[p].iter().enumerate() {
                    let required = same_quest(&e.requires);
                    if required.iter().any(|v| ruled.contains(v)) {
                        // Needs a stage that is ruled out later: this way is impossible.
                        continue;
                    }
                    let step = if !earlier.is_empty() {
                        // Rewards below a stage required on the way in only set an old stage again.
                        let floor = required.iter().copied().max().unwrap_or(i64::MIN);
                        let fresh: Vec<i64> = earlier.iter().copied().filter(|&v| v >= floor).collect();
                        preds.extend(if fresh.is_empty() { required } else { fresh });
                        Step::End
                    } else if !required.is_empty() {
                        preds.extend(required);
                        Step::End
                    } else if let Some(from) = e.from {
                        let mut ruled = ruled.clone();
                        ruled.extend(ruled_out(&e.requires));
                        // A stage removed back there may be missing afterwards without contradiction.
                        let removed = removed_stages(flow.cx.phrases[from], quest);
                        ruled.retain(|v| !removed.contains(v));
                        ruled.sort_unstable();
                        ruled.dedup();
                        if self.visit(from, &ruled) {
                            next.push((from, ruled));
                        }
                        Step::On(from)
                    } else {
                        Step::End
                    };
                    steps.entry(p).or_default().push((i, step));
                }
            }
            frontier = next;
        }
        let cut = !frontier.is_empty();
        preds.remove(&stage);

        // A need is met on every way if no way ends without it.
        let need_of = |p: usize, i: usize| flow.inc[p][i].requires.iter().filter_map(|r| lk.need(r, quest));
        let mut candidates: Vec<Need> = Vec::new();
        for (&p, list) in &steps {
            for &(i, _) in list {
                need_of(p, i).for_each(|n| push_unique(&mut candidates, n));
            }
        }
        let ends_without = |avoid: Option<&Need>| -> bool {
            let mut seen = BTreeSet::from([site]);
            let mut stack = vec![site];
            while let Some(p) = stack.pop() {
                if starts.contains(&p) {
                    return true;
                }
                for &(i, step) in steps.get(&p).into_iter().flatten() {
                    if avoid.is_some_and(|n| need_of(p, i).any(|m| &m == n)) {
                        continue;
                    }
                    match step {
                        Step::End => return true,
                        Step::On(from) => {
                            if seen.insert(from) {
                                stack.push(from);
                            }
                        }
                    }
                }
            }
            false
        };
        if !ends_without(None) {
            return (preds, None, cut);
        }
        let needs = candidates.into_iter().filter(|n| !ends_without(Some(n))).collect();
        (preds, Some(needs), cut)
    }
}

/// `removeQuestProgress` rewards of a phrase for one quest.
fn removed_stages(p: &RawPhrase, quest: &str) -> Vec<i64> {
    p.rewards
        .iter()
        .filter(|r| r.reward_type == "removeQuestProgress" && r.reward_id.as_deref() == Some(quest))
        .map(|r| r.value.unwrap_or(0))
        .collect()
}

/// Builds one quest's graph and finds who starts it.
fn graph(quest: &Quest, q: QuestIdx, found: &Found, cx: &Conversations) -> (QuestGraph, Option<ActorIdx>) {
    let mut stages: Vec<&QuestStage> = quest.stages.iter().collect();
    stages.sort_by_key(|s| s.progress);
    let mut node_of: HashMap<i64, u32> = HashMap::new();
    for (i, s) in stages.iter().enumerate() {
        node_of.entry(s.progress as i64).or_insert(i as u32);
    }
    let empty = BTreeMap::new();
    let preds = found.preds.get(&q).unwrap_or(&empty);

    let mut edges = BTreeSet::new();
    let nodes: Vec<StageNode> = stages
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let key = (q, s.progress as i64);
            for a in declared_preds(s.progress as i64, preds, &node_of) {
                if a != i as u32 {
                    edges.insert((a, i as u32));
                }
            }
            let mut set_by = Vec::new();
            for &site in found.setters.get(&key).into_iter().flatten() {
                let phrase = cx.phrases[site].id.clone();
                match cx.reached_by[site].as_slice() {
                    [] => push_unique(&mut set_by, SetBy { actor: None, phrase }),
                    actors => {
                        for &a in actors {
                            push_unique(&mut set_by, SetBy { actor: Some(a), phrase: phrase.clone() });
                        }
                    }
                }
            }
            StageNode {
                progress: s.progress,
                xp: s.xp,
                finishes: s.finishes,
                set_by,
                needs: found.needs.get(&key).cloned().flatten().unwrap_or_default(),
            }
        })
        .collect();
    let starts_with = nodes.first().and_then(|n| n.set_by.iter().filter_map(|s| s.actor).min());
    (QuestGraph { nodes, edges: edges.into_iter().collect() }, starts_with)
}

/// Predecessors of a stage value among the declared stages, looking through
/// undeclared values (flags).
fn declared_preds(stage: i64, preds: &BTreeMap<i64, BTreeSet<i64>>, node_of: &HashMap<i64, u32>) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    let mut seen = BTreeSet::from([stage]);
    let mut stack = vec![stage];
    while let Some(v) = stack.pop() {
        for &a in preds.get(&v).into_iter().flatten() {
            if let Some(&n) = node_of.get(&a) {
                out.insert(n);
            } else if seen.insert(a) {
                stack.push(a);
            }
        }
    }
    out
}

/// Warns for stages of log-shown quests without an incoming edge. The first
/// stage is exempt, and so is a stage with a [`Need::Quest`]: a stage of
/// another quest gates it, which is a recovered prerequisite even though it
/// is not an edge of this graph (ruling of the task 5 review).
fn warn_stages_without_prerequisite(ds: &Dataset, warnings: &mut Vec<Warning>) {
    for quest in ds.quests.iter().filter(|q| q.show_in_log) {
        let g = &quest.graph;
        let has_incoming: BTreeSet<u32> = g.edges.iter().map(|e| e.1).collect();
        for (i, n) in g.nodes.iter().enumerate().skip(1) {
            let other_quest = n.needs.iter().any(|n| matches!(n, Need::Quest { .. }));
            if !has_incoming.contains(&(i as u32)) && !other_quest {
                warnings.push(Warning::StageWithoutPrerequisite { quest: quest.id.clone(), progress: n.progress });
            }
        }
    }
}

/// Quests (shown in the log) whose stages an actor's conversation sets or
/// requires (not negated), per actor, sorted.
fn actor_quests(cx: &Conversations, lk: &Lookups, ds: &Dataset) -> Vec<Vec<QuestIdx>> {
    cx.reach
        .iter()
        .map(|reach| {
            let mut out = BTreeSet::new();
            for &p in reach {
                let phrase = cx.phrases[p];
                let required =
                    cx.live_replies(p).iter().flat_map(|r| &r.requires).filter_map(|r| Req::new(r).quest_stage());
                for (q, _) in stage_rewards(phrase).chain(required) {
                    if let Some(&q) = lk.quests.get(q).filter(|q| ds.quests[q.index()].show_in_log) {
                        out.insert(q);
                    }
                }
            }
            out.into_iter().collect()
        })
        .collect()
}

/// Items a phrase hands out: `giveItem` with a positive amount and the
/// entries of a `dropList` reward.
fn given_items(p: &RawPhrase, lk: &Lookups, ds: &Dataset, warnings: &mut Vec<Warning>) -> Vec<ItemIdx> {
    let mut out = Vec::new();
    for r in &p.rewards {
        let id = r.reward_id.as_deref().unwrap_or_default();
        let mut unresolved = |to_kind| {
            warnings.push(Warning::UnresolvedRef {
                from_kind: "phrase",
                from_id: p.id.clone(),
                to_kind,
                to_id: id.to_string(),
            })
        };
        match r.reward_type.as_str() {
            "giveItem" if r.value.unwrap_or(1) > 0 => match lk.items.get(id) {
                Some(&i) => out.push(i),
                None => unresolved("item"),
            },
            "dropList" => match lk.droplists.get(id) {
                Some(&d) => out.extend(ds.droplists[d.index()].entries.iter().map(|e| e.item)),
                None => unresolved("droplist"),
            },
            _ => {}
        }
    }
    out
}

/// `Item::given_by_quests`, per item: for every phrase that hands out items
/// and that an actor's conversation reaches, the quests (shown in the log)
/// advanced in the same chain: by the phrase itself, else by the nearest
/// phrases before it, else by the nearest after it (at most
/// [`ITEM_QUEST_DISTANCE`] phrases away).
fn items_given(flow: &Flow, lk: &Lookups, ds: &Dataset, warnings: &mut Vec<Warning>) -> Vec<Vec<(QuestIdx, ActorIdx)>> {
    let cx = flow.cx;
    let mut out: Vec<BTreeSet<(QuestIdx, ActorIdx)>> = vec![BTreeSet::new(); ds.items.len()];
    let advanced = |p: usize| -> BTreeSet<QuestIdx> {
        stage_rewards(cx.phrases[p])
            .filter_map(|(q, _)| lk.quests.get(q).copied())
            .filter(|q| ds.quests[q.index()].show_in_log)
            .collect()
    };
    for (p, phrase) in cx.phrases.iter().enumerate() {
        let items = given_items(phrase, lk, ds, warnings);
        if items.is_empty() || cx.reached_by[p].is_empty() {
            continue;
        }
        let back = |x: usize| flow.inc[x].iter().filter_map(|e| e.from).collect::<Vec<_>>();
        let forward = |x: usize| cx.live_replies(x).iter().filter_map(|r| cx.next(r)).collect::<Vec<_>>();
        let mut quests = advanced(p);
        if quests.is_empty() {
            quests = nearest(p, &back, &advanced);
        }
        if quests.is_empty() {
            quests = nearest(p, &forward, &advanced);
        }
        for &item in &items {
            for &q in &quests {
                for &a in &cx.reached_by[p] {
                    out[item.index()].insert((q, a));
                }
            }
        }
    }
    out.into_iter().map(|s| s.into_iter().collect()).collect()
}

/// Breadth-first search from `start` along `step` for the nearest phrases
/// where `found` is non-empty; returns the union at that distance.
fn nearest<T: Ord>(
    start: usize,
    step: &dyn Fn(usize) -> Vec<usize>,
    found: &dyn Fn(usize) -> BTreeSet<T>,
) -> BTreeSet<T> {
    let mut seen = BTreeSet::from([start]);
    let mut frontier = vec![start];
    for _ in 0..ITEM_QUEST_DISTANCE {
        let next: Vec<usize> = frontier.iter().flat_map(|&p| step(p)).filter(|&p| seen.insert(p)).collect();
        let hits: BTreeSet<T> = next.iter().flat_map(|&p| found(p)).collect();
        if !hits.is_empty() || next.is_empty() {
            return hits;
        }
        frontier = next;
    }
    BTreeSet::new()
}
