//! The maps stage: turns the raw `.tmx` files and `worldmap.xml` into
//! `Dataset::{maps, segments, groups, unplaced_maps}` plus `Built::map_details`
//! and fills `Actor::locations`.
//!
//! Tile layers are not stored in the dataset (see [`crate::tmx::TmxMap`]);
//! only the objects the local map page needs are.
//!
//! # Spawn groups
//!
//! Every spawn zone has a *spawn group*: its `spawngroup` property, or its
//! object name when that is missing, lowercased (as in the old site's
//! `linkTemp`). An actor belongs to the group named by its own id (lowercased)
//! and to the group named by its `spawnGroup` field, if different. A zone's
//! `actors` are the members of its group, in actor order; an actor's
//! `locations` are the maps with such a zone (map order, once per map) and
//! `MapMeta::actors` is the reverse. Groups without any member are not
//! reported: the game has many that only exist for scripts.
//!
//! # Spawn areas of conversation rewards
//!
//! A `spawnAll` reward names a map and a spawn *area*: the name of a spawn
//! object on that map. `MapDetails::spawn_area_monsters(maps, map_id, area_name)`
//! returns the actors of the zones with that name (see its docs); the
//! conversation stage uses it to link such rewards to monsters.

use crate::groups::{self, GroupsConfig};
use crate::pipeline::Built;
use crate::raw::{RawGame, RawPhrase};
use crate::tmx::{self, TmxMap};
use crate::warnings::Warning;
use crate::worldmap::{self, display_name};
use dhayavar_model::*;
use std::collections::{BTreeSet, HashMap};

/// Runs the stage on a dataset that already has actors, droplists and
/// conversations linked. Problems become warnings; nothing here panics.
pub fn link_maps(raw: &RawGame, built: &mut Built, warnings: &mut Vec<Warning>) {
    let ds = &mut built.core;
    let parsed = parse_maps(raw, warnings);
    let map_index: HashMap<String, MapIdx> =
        parsed.iter().enumerate().map(|(i, (id, _))| (id.clone(), MapIdx(i as u32))).collect();

    ds.maps = parsed
        .iter()
        .map(|(id, t)| MapMeta {
            id: id.clone(),
            name: display_name(id),
            width: t.width,
            height: t.height,
            actors: Vec::new(),
            exits: Vec::new(),
            segment: None,
        })
        .collect();

    link_segments(raw, ds, &map_index, warnings);
    ds.unplaced_maps = ds.maps.iter().enumerate().filter(|(_, m)| m.segment.is_none()).map(|(i, _)| MapIdx(i as u32)).collect();

    let zone_actors = spawn_group_members(raw, ds);
    let phrases: HashMap<&str, &RawPhrase> = raw.phrases.iter().map(|p| (p.id.as_str(), p)).collect();
    let droplists: HashMap<&str, DroplistIdx> =
        ds.droplists.iter().enumerate().map(|(i, d)| (d.id.as_str(), DroplistIdx(i as u32))).collect();

    let mut unresolved = |from_id: &str, to_kind: &'static str, to_id: &str| {
        warnings.push(Warning::UnresolvedRef {
            from_kind: "map",
            from_id: from_id.to_string(),
            to_kind,
            to_id: to_id.to_string(),
        });
    };

    let mut details = Vec::with_capacity(parsed.len());
    for (i, (id, t)) in parsed.into_iter().enumerate() {
        let mut spawns = t.spawns;
        let mut on_map = BTreeSet::new();
        for z in &mut spawns {
            z.actors = zone_actors.get(&z.spawn_group).cloned().unwrap_or_default();
            on_map.extend(z.actors.iter().copied());
        }
        let mut exits = t.exits;
        for e in &mut exits {
            e.target = map_index.get(e.to_map.as_str()).copied();
            // An exit without a target map (empty `map` property) moves within the same map.
            if e.target.is_none() && !e.to_map.is_empty() {
                unresolved(&id, "map", &e.to_map);
            }
        }
        let mut signs = t.signs;
        for s in &mut signs {
            match phrases.get(s.name.as_str()) {
                Some(p) => s.message = p.message.clone().unwrap_or_default(),
                None => unresolved(&id, "phrase", &s.name),
            }
        }
        let mut containers = t.containers;
        for c in &mut containers {
            c.droplist = droplists.get(c.name.as_str()).copied();
            if c.droplist.is_none() {
                unresolved(&id, "droplist", &c.name);
            }
        }

        let meta = &mut ds.maps[i];
        for e in &exits {
            if let Some(t) = e.target {
                if !meta.exits.contains(&t) {
                    meta.exits.push(t);
                }
            }
        }
        meta.actors = on_map.iter().copied().collect();
        for a in on_map {
            ds.actors[a.index()].locations.push(MapIdx(i as u32));
        }
        details.push(MapDetail { width: t.width, height: t.height, spawns, signs, containers, scripts: t.scripts, exits });
    }
    built.map_details = MapDetails { details };
}

/// Parses every map file; a broken file is warned about and left out. A map
/// id that occurs twice keeps its last copy (at its first position).
pub(crate) fn parse_maps(raw: &RawGame, warnings: &mut Vec<Warning>) -> Vec<(String, TmxMap)> {
    let mut out: Vec<(String, TmxMap)> = Vec::new();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for m in &raw.maps {
        let t = match tmx::parse(&m.xml) {
            Ok(t) => t,
            Err(e) => {
                warnings.push(Warning::MapParse { map: format!("{}.tmx", m.id), message: e.to_string() });
                continue;
            }
        };
        match seen.get(m.id.as_str()) {
            Some(&at) => {
                let file = format!("xml/{}.tmx", m.id);
                warnings.push(Warning::DuplicateId { kind: "map", id: m.id.clone(), files: vec![file.clone(), file] });
                out[at].1 = t;
            }
            None => {
                seen.insert(&m.id, out.len());
                out.push((m.id.clone(), t));
            }
        }
    }
    out
}

/// Fills `segments`, `groups` and `MapMeta::segment` from `worldmap.xml`.
fn link_segments(raw: &RawGame, ds: &mut Dataset, map_index: &HashMap<String, MapIdx>, warnings: &mut Vec<Warning>) {
    let world = match worldmap::parse(&raw.worldmap_xml) {
        Ok(w) => w,
        Err(e) => {
            warnings.push(Warning::MapParse { map: "worldmap.xml".to_string(), message: e.to_string() });
            return;
        }
    };
    for s in &world {
        let mut segment = Segment {
            id: s.id.clone(),
            name: display_name(&s.id),
            summary: String::new(),
            x: s.x,
            y: s.y,
            maps: Vec::new(),
            positions: Vec::new(),
        };
        for placed in &s.maps {
            let Some(&idx) = map_index.get(placed.id.as_str()) else {
                warnings.push(Warning::UnresolvedRef {
                    from_kind: "segment",
                    from_id: s.id.clone(),
                    to_kind: "map",
                    to_id: placed.id.clone(),
                });
                continue;
            };
            let meta = &mut ds.maps[idx.index()];
            match meta.segment {
                None => meta.segment = Some(ds.segments.len() as u32),
                Some(first) => warnings.push(Warning::MapInSeveralSegments {
                    map: placed.id.clone(),
                    first: ds.segments[first as usize].id.clone(),
                    second: s.id.clone(),
                }),
            }
            segment.maps.push(idx);
            segment.positions.push((placed.x, placed.y));
        }
        ds.segments.push(segment);
    }

    let (grouped, group_warnings) = groups::assign(&world, &GroupsConfig::builtin());
    warnings.extend(group_warnings);
    for g in &grouped {
        for l in &g.levels {
            ds.segments[l.segment as usize].name = match g.kind {
                GroupKind::Family => format!("{} {}", g.name, l.label),
                _ => l.label.clone(),
            };
        }
    }
    ds.groups = grouped;
}

/// Spawn group (lowercase) to the actors that belong to it, in actor order.
fn spawn_group_members(raw: &RawGame, ds: &Dataset) -> HashMap<String, Vec<ActorIdx>> {
    let declared: HashMap<&str, &str> = raw
        .monsters
        .iter()
        .filter_map(|m| m.spawn_group.as_deref().filter(|g| !g.is_empty()).map(|g| (m.id.as_str(), g)))
        .collect();
    let mut members: HashMap<String, Vec<ActorIdx>> = HashMap::new();
    for (i, a) in ds.actors.iter().enumerate() {
        let idx = ActorIdx(i as u32);
        let own = a.id.to_lowercase();
        if let Some(g) = declared.get(a.id.as_str()).map(|g| g.to_lowercase()).filter(|g| *g != own) {
            members.entry(g).or_default().push(idx);
        }
        members.entry(own).or_default().push(idx);
    }
    members
}
