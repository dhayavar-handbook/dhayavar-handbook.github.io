//! The Maps section: the global world map with its panel and search, and the
//! local page of one map with its markers.

pub mod global;
pub mod local;
pub mod panel;
pub mod viewport;
pub mod viewport_math;

use crate::pages::common::actor_route;
use crate::router::use_router;
use dhayavar_model::{ActorKind, Dataset, MapDetail, MapIdx, MapMeta, Segment};
use leptos::prelude::*;
use viewport_math::Rect;

/// Pixels per world-map tile unit: the game's tile size.
pub const TILE_PX: f64 = 32.0;
/// Edge of a monster icon on a local map, and the gap between neighbours.
const MONSTER_PX: f64 = 32.0;
const MONSTER_GAP: f64 = 4.0;

/// `/maps` is the global map; `/maps/<id>` one map.
#[component]
pub fn MapsPage() -> impl IntoView {
    let router = use_router();
    let id = Memo::new(move |_| router.route().and_then(|r| r.id().map(str::to_string)));
    move || match id.get() {
        None => global::GlobalMapPage().into_any(),
        Some(id) => view! { <local::LocalMapPage id/> }.into_any(),
    }
}

/// A map placed on a segment's canvas, in pixels from the canvas corner.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub map: MapIdx,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Where each map of `segment` sits, and the area they cover. The world map
/// counts in tiles; the canvas is in pixels with the top-left map at 0,0.
pub fn layout_segment(maps: &[MapMeta], segment: &Segment) -> (Rect, Vec<Placed>) {
    let placed: Vec<(MapIdx, i32, i32, u32, u32)> = segment
        .maps
        .iter()
        .zip(&segment.positions)
        .filter_map(|(&m, &(x, y))| maps.get(m.index()).map(|meta| (m, x, y, meta.width, meta.height)))
        .collect();
    let Some(min_x) = placed.iter().map(|p| p.1).min() else {
        return (Rect::new(0.0, 0.0, 1.0, 1.0), Vec::new());
    };
    let min_y = placed.iter().map(|p| p.2).min().unwrap_or(0);
    let max_x = placed.iter().map(|p| p.1 + p.3 as i32).max().unwrap_or(min_x);
    let max_y = placed.iter().map(|p| p.2 + p.4 as i32).max().unwrap_or(min_y);
    let items = placed
        .into_iter()
        .map(|(map, x, y, w, h)| Placed {
            map,
            x: f64::from(x - min_x) * TILE_PX,
            y: f64::from(y - min_y) * TILE_PX,
            w: f64::from(w) * TILE_PX,
            h: f64::from(h) * TILE_PX,
        })
        .collect();
    let bounds = Rect::new(0.0, 0.0, f64::from(max_x - min_x) * TILE_PX, f64::from(max_y - min_y) * TILE_PX);
    (bounds, items)
}

/// Something drawn over a local map.
#[derive(Debug, Clone, PartialEq)]
pub struct Marker {
    /// `kind:index`, unique on the page.
    pub key: String,
    pub kind: &'static str,
    /// Position and size in map pixels.
    pub rect: (f64, f64, f64, f64),
    pub label: String,
    /// What `?focus=` may name: object names, and for spawn zones the ids of
    /// the actors that spawn there.
    pub keys: Vec<String>,
    /// (text, href) of what the marker leads to.
    pub links: Vec<(String, String)>,
    /// Icon to draw instead of a box (monsters and NPCs).
    pub icon: Option<String>,
}

impl Marker {
    pub fn center(&self) -> (f64, f64) {
        (self.rect.0 + self.rect.2 / 2.0, self.rect.1 + self.rect.3 / 2.0)
    }

    pub fn matches(&self, focus: &str) -> bool {
        !focus.is_empty() && self.keys.iter().any(|k| k == focus)
    }
}

/// Percent-encodes a query value: everything but letters, digits and `-_.~`.
pub fn encode_component(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn rect_of(r: &dhayavar_model::MapRect) -> (f64, f64, f64, f64) {
    (f64::from(r.x), f64::from(r.y), f64::from(r.w), f64::from(r.h))
}

/// The markers of one map: the monsters and NPCs of its spawn zones, signs,
/// containers and exits.
pub fn markers_of(ds: &Dataset, detail: &MapDetail) -> Vec<Marker> {
    let mut out = Vec::new();
    // A spawn zone is not drawn; the monsters that spawn there are, as a block
    // of icons centered on the zone.
    for (i, z) in detail.spawns.iter().enumerate() {
        let spawned: Vec<_> = z
            .actors
            .iter()
            .filter_map(|&a| Some((ds.actors.get(a.index())?, actor_route(ds, a)?)))
            .collect();
        let n = spawned.len();
        if n == 0 {
            continue;
        }
        let pitch = MONSTER_PX + MONSTER_GAP;
        let (zx, zy, zw, zh) = rect_of(&z.rect);
        let cols = (((zw + MONSTER_GAP) / pitch).floor() as usize).clamp(1, n);
        let rows = n.div_ceil(cols);
        let top = zy + zh / 2.0 - (rows as f64 * pitch - MONSTER_GAP) / 2.0;
        for (j, (actor, (route, name))) in spawned.into_iter().enumerate() {
            let (row, col) = (j / cols, j % cols);
            // The last row may be short: center it under the others.
            let in_row = if row == rows - 1 { n - row * cols } else { cols };
            let left = zx + zw / 2.0 - (in_row as f64 * pitch - MONSTER_GAP) / 2.0;
            out.push(Marker {
                key: format!("monster:{i}:{j}"),
                kind: if actor.kind() == ActorKind::Monster { "monster" } else { "npc" },
                rect: (left + col as f64 * pitch, top + row as f64 * pitch, MONSTER_PX, MONSTER_PX),
                label: name.clone(),
                keys: vec![actor.id.clone(), z.name.clone(), z.spawn_group.clone()],
                links: vec![(name, route.path())],
                icon: actor.icon.clone(),
            });
        }
    }
    for (i, s) in detail.signs.iter().enumerate() {
        let label = if s.message.is_empty() { s.name.clone() } else { s.message.clone() };
        out.push(Marker { key: format!("sign:{i}"), kind: "sign", rect: rect_of(&s.rect), label, keys: vec![s.name.clone()], links: vec![], icon: None });
    }
    for (i, c) in detail.containers.iter().enumerate() {
        let list = c.droplist.and_then(|d| ds.droplists.get(d.index())).map(|d| d.id.clone());
        let label = format!("Container{}", list.map(|l| format!(" ({l})")).unwrap_or_default());
        out.push(Marker { key: format!("container:{i}"), kind: "container", rect: rect_of(&c.rect), label, keys: vec![c.name.clone()], links: vec![], icon: None });
    }
    for (i, e) in detail.exits.iter().enumerate() {
        let target = e.target.and_then(|t| ds.maps.get(t.index()));
        let (label, links) = match target {
            Some(t) => {
                let href = format!("/maps/{}?focus={}", t.id, encode_component(&e.place));
                (format!("Exit to {}", t.name), vec![(t.name.clone(), href)])
            }
            None if e.to_map.is_empty() => ("Exit".to_string(), vec![]),
            None => (format!("Exit to {}", e.to_map), vec![]),
        };
        out.push(Marker { key: format!("exit:{i}"), kind: "exit", rect: rect_of(&e.rect), label, keys: vec![e.name.clone()], links, icon: None });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use dhayavar_model::{ActorIdx, MapExit, MapRect, SpawnZone};

    fn meta(id: &str, w: u32, h: u32) -> MapMeta {
        MapMeta { id: id.into(), name: id.into(), width: w, height: h, actors: vec![], exits: vec![], segment: None }
    }

    #[test]
    fn segment_layout_places_maps_relative_to_their_bounds() {
        let maps = vec![meta("a", 30, 20), meta("b", 30, 30)];
        let seg = Segment {
            id: "s".into(),
            name: "S".into(),
            summary: String::new(),
            x: 0,
            y: 0,
            maps: vec![MapIdx(0), MapIdx(1)],
            positions: vec![(100, 50), (130, 60)],
        };
        let (bounds, placed) = layout_segment(&maps, &seg);
        assert_eq!(placed[0], Placed { map: MapIdx(0), x: 0.0, y: 0.0, w: 960.0, h: 640.0 });
        assert_eq!(placed[1], Placed { map: MapIdx(1), x: 960.0, y: 320.0, w: 960.0, h: 960.0 });
        assert_eq!((bounds.w, bounds.h), (1920.0, 1280.0));
    }

    #[test]
    fn an_empty_segment_has_a_harmless_unit_area() {
        let (bounds, placed) = layout_segment(&[], &Segment { id: "e".into(), name: "E".into(), summary: String::new(), x: 0, y: 0, maps: vec![], positions: vec![] });
        assert!(placed.is_empty());
        assert_eq!((bounds.w, bounds.h), (1.0, 1.0));
    }

    #[test]
    fn exit_markers_link_to_the_neighbour_with_the_arrival_place_as_focus() {
        let mut ds = Dataset::default();
        ds.maps = vec![meta("home", 10, 10), meta("cave one", 10, 10)];
        let detail = MapDetail {
            exits: vec![MapExit {
                rect: MapRect { x: 0, y: 0, w: 32, h: 32 },
                name: "door".into(),
                to_map: "cave one".into(),
                place: "from home & back".into(),
                target: Some(MapIdx(1)),
            }],
            ..Default::default()
        };
        let m = markers_of(&ds, &detail);
        assert_eq!(m[0].links, vec![("cave one".to_string(), "/maps/cave one?focus=from%20home%20%26%20back".to_string())]);
        assert!(m[0].matches("door") && !m[0].matches("") && !m[0].matches("nope"));
        assert_eq!(m[0].center(), (16.0, 16.0));
    }

    fn wolf(id: &str, name: &str) -> dhayavar_model::Actor {
        dhayavar_model::Actor {
            id: id.into(),
            name: name.into(),
            icon: Some("monsters:1".into()),
            max_hp: 5,
            max_ap: 10,
            attack_chance: 50,
            attack_cost: 10,
            damage_min: 1,
            damage_max: 2,
            block_chance: 0,
            damage_resistance: 0,
            critical_chance: 0,
            critical_multiplier: 1.0,
            move_cost: 10,
            exp: 0,
            unique: false,
            faction: String::new(),
            monster_class: String::new(),
            effects: Default::default(),
            droplist: None,
            shop: vec![],
            locations: vec![],
            quests: vec![],
            can_turn_hostile: vec![],
            friendly: false,
        }
    }

    fn zone(w: i32, actors: Vec<ActorIdx>) -> SpawnZone {
        SpawnZone { rect: MapRect { x: 100, y: 200, w, h: 96 }, name: "den".into(), spawn_group: "wolves".into(), quantity: 1, actors }
    }

    #[test]
    fn a_spawn_zone_shows_its_monsters_not_its_area() {
        let mut ds = Dataset::default();
        ds.actors = vec![wolf("wolf", "Wolf"), wolf("cub", "Wolf cub")];
        let detail = MapDetail { spawns: vec![zone(96, vec![ActorIdx(0), ActorIdx(1), ActorIdx(9)])], ..Default::default() };
        let m = markers_of(&ds, &detail);
        assert_eq!(m.len(), 2, "one marker per monster; a stale actor index is skipped");
        assert!(m.iter().all(|m| m.kind == "monster"));
        assert_eq!((m[0].label.as_str(), m[1].label.as_str()), ("Wolf", "Wolf cub"));
        assert_eq!(m[0].icon.as_deref(), Some("monsters:1"));
        assert_eq!(m[0].links, vec![("Wolf".to_string(), "/monsters/wolf/".to_string())]);
        // A marker is one icon, not the zone's area.
        assert_eq!((m[0].rect.2, m[0].rect.3), (32.0, 32.0));
        // Side by side around the zone's center (100 + 48, 200 + 48).
        let (a, b) = (m[0].center(), m[1].center());
        assert_eq!(a.1, b.1);
        assert!(((a.0 + b.0) / 2.0 - 148.0).abs() < 1e-9 && ((a.1) - 248.0).abs() < 1e-9);
        assert!(a.0 < b.0 && (b.0 - a.0) >= 32.0);
    }

    #[test]
    fn monster_markers_answer_to_actor_id_zone_name_and_spawn_group() {
        let mut ds = Dataset::default();
        ds.actors = vec![wolf("wolf", "Wolf")];
        let detail = MapDetail { spawns: vec![zone(96, vec![ActorIdx(0)])], ..Default::default() };
        let m = markers_of(&ds, &detail);
        assert!(m[0].matches("wolf") && m[0].matches("den") && m[0].matches("wolves"));
    }

    #[test]
    fn a_crowded_zone_wraps_its_monsters_into_rows_inside_the_zone() {
        let mut ds = Dataset::default();
        ds.actors = (0..6).map(|i| wolf(&format!("w{i}"), "W")).collect();
        let detail = MapDetail { spawns: vec![zone(96, (0..6).map(ActorIdx).collect())], ..Default::default() };
        let m = markers_of(&ds, &detail);
        let rows: std::collections::BTreeSet<i64> = m.iter().map(|m| m.rect.1 as i64).collect();
        assert!(rows.len() >= 2, "six icons do not fit one row of a 96 px zone: {rows:?}");
        let mid_y = m.iter().map(|m| m.center().1).sum::<f64>() / 6.0;
        assert!((mid_y - 248.0).abs() < 1e-9, "the block stays centered on the zone");
    }

    #[test]
    fn encode_component_keeps_safe_characters_only() {
        assert_eq!(encode_component("a-b_c.d~E9"), "a-b_c.d~E9");
        assert_eq!(encode_component("é /"), "%C3%A9%20%2F");
    }
}
