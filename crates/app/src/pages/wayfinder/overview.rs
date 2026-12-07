//! The route drawn over the world map: one picture per segment the route
//! touches, with the walking legs as lines. Steps on maps that are not on the
//! world map are counted, not drawn.

use crate::data::use_map_images;
use crate::pages::maps::viewport::{Viewport, ViewportCtl};
use crate::pages::maps::viewport_math::Rect;
use crate::pages::maps::{layout_segment, TILE_PX};
use dhayavar_game_logic::wayfinder::Step;
use dhayavar_model::{Dataset, MapIdx};
use leptos::prelude::*;
use std::rc::Rc;

/// The walking legs of a route on one segment, in canvas pixels (the canvas
/// [`layout_segment`] lays out).
#[derive(Debug, Clone, PartialEq)]
pub struct SegmentRoute {
    pub segment: usize,
    pub lines: Vec<Vec<(f64, f64)>>,
}

/// What the overview draws, and how many steps it cannot.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OverviewRoute {
    /// Segments in the order the route first reaches them.
    pub segments: Vec<SegmentRoute>,
    /// Steps on maps that are not on the world map.
    pub unplaced: usize,
}

/// The map a step happens on, if it has one (the mine hop crosses several).
fn step_map(step: &Step) -> Option<MapIdx> {
    match step {
        Step::Walk { map, .. } | Step::Teleport { map, .. } | Step::DoorSwap { map, .. } => Some(*map),
        Step::MapChange { from_map, .. } => Some(*from_map),
        Step::MineHop { .. } => None,
    }
}

/// One polyline per walking leg, grouped by the segment its map sits on, in
/// world-map canvas pixels: the map's position plus the tile offset.
pub fn overview_polyline(steps: &[Step], ds: &Dataset) -> OverviewRoute {
    let mut out = OverviewRoute::default();
    for step in steps {
        let Some(map) = step_map(step) else { continue };
        let placed = ds
            .maps
            .get(map.index())
            .and_then(|m| m.segment)
            .and_then(|s| ds.segments.get(s as usize).map(|seg| (s as usize, seg)))
            .and_then(|(s, seg)| layout_segment(&ds.maps, seg).1.into_iter().find(|p| p.map == map).map(|p| (s, p)));
        let Some((segment, spot)) = placed else {
            out.unplaced += 1;
            continue;
        };
        let index = match out.segments.iter().position(|s| s.segment == segment) {
            Some(i) => i,
            None => {
                out.segments.push(SegmentRoute { segment, lines: Vec::new() });
                out.segments.len() - 1
            }
        };
        if let Step::Walk { tiles, .. } = step {
            let line = tiles.iter().map(|&(x, y)| (spot.x + (f64::from(x) + 0.5) * TILE_PX, spot.y + (f64::from(y) + 0.5) * TILE_PX)).collect();
            out.segments[index].lines.push(line);
        }
    }
    out
}

/// How wide the route line is drawn on screen, in pixels.
const LINE_PX: f64 = 3.0;

/// Stroke width in map units that shows as [`LINE_PX`] at the viewport's
/// current zoom. (`vector-effect: non-scaling-stroke` does not paint on the
/// big, scaled-down world map in Chromium, so the width follows the zoom.)
pub fn line_width(ctl: ViewportCtl) -> impl Fn() -> String + Clone + 'static {
    move || format!("{:.2}", LINE_PX / ctl.view().get().scale.max(1e-6))
}

pub fn points(line: &[(f64, f64)]) -> String {
    line.iter().map(|(x, y)| format!("{x},{y}")).collect::<Vec<_>>().join(" ")
}

#[component]
pub fn Overview(ds: Rc<Dataset>, steps: Signal<Vec<Step>>) -> impl IntoView {
    let ds = StoredValue::new_local(ds);
    let route = Memo::new(move |_| ds.with_value(|ds| overview_polyline(&steps.get(), ds)));
    move || {
        let route = route.get();
        let note = (route.unplaced > 0).then(|| {
            let n = route.unplaced;
            view! { <p class="status" data-way-unplaced>{format!("{n} {} on maps that are not on the world map", if n == 1 { "step is" } else { "steps are" })}</p> }
        });
        let drawn = route.segments.into_iter().map(|s| view! { <SegmentView ds=ds.get_value() route=s/> }).collect_view();
        view! { <section class="way-overview" data-way-overview><h2>"On the world map"</h2>{note}{drawn}</section> }
    }
}

#[component]
fn SegmentView(ds: Rc<Dataset>, route: SegmentRoute) -> impl IntoView {
    let images = use_map_images();
    let Some(seg) = ds.segments.get(route.segment) else { return ().into_any() };
    let (bounds, placed) = layout_segment(&ds.maps, seg);
    let ctl = ViewportCtl::new(Rect::new(0.0, 0.0, bounds.w, bounds.h));
    let name = seg.name.clone();
    let ds = StoredValue::new_local(ds);
    let pictures = move || {
        let images = images.get().and_then(Result::ok);
        placed
            .iter()
            .map(|p| {
                let id = ds.with_value(|ds| ds.maps[p.map.index()].id.clone());
                let src = images.as_ref().and_then(|i| i.maps.get(&id)).map(|i| format!("/maps/{}", i.thumb));
                let style = format!("left:{}px;top:{}px;width:{}px;height:{}px", p.x, p.y, p.w, p.h);
                view! { <span class="gmap" style=style><img alt="" draggable="false" src=src/></span> }
            })
            .collect_view()
    };
    let lines = route
        .lines
        .iter()
        .map(|l| view! { <polyline points=points(l) fill="none" stroke="#ffd54a" stroke-width=line_width(ctl) stroke-linejoin="round" stroke-linecap="round"/> })
        .collect_view();
    view! {
        <h3>{name.clone()}</h3>
        <Viewport ctl label=format!("Route over {name}")>
            {pictures}
            <svg class="way-route" data-way-route width=bounds.w height=bounds.h>{lines}</svg>
        </Viewport>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    use dhayavar_model::{MapMeta, Segment};

    fn meta(id: &str, segment: Option<u32>) -> MapMeta {
        MapMeta { id: id.into(), name: id.into(), width: 30, height: 20, actors: vec![], exits: vec![], segment }
    }

    fn world() -> Dataset {
        let mut ds = Dataset::default();
        ds.maps = vec![meta("a", Some(0)), meta("b", Some(0)), meta("cave", None)];
        ds.segments = vec![Segment {
            id: "s".into(),
            name: "S".into(),
            summary: String::new(),
            x: 0,
            y: 0,
            maps: vec![MapIdx(0), MapIdx(1)],
            positions: vec![(100, 50), (130, 50)],
        }];
        ds
    }

    #[test]
    fn polyline_uses_map_position_and_tile_offset() {
        let ds = world();
        let steps = vec![
            Step::Walk { map: MapIdx(0), tiles: vec![(0, 0), (1, 0)] },
            Step::MapChange { edge: 0, from_map: MapIdx(0), to_map: MapIdx(1) },
            Step::Walk { map: MapIdx(1), tiles: vec![(2, 3)] },
        ];
        let r = overview_polyline(&steps, &ds);
        assert_eq!(r.unplaced, 0);
        assert_eq!(r.segments.len(), 1);
        // Map a is at the canvas corner, map b 30 tiles (960 px) to its right.
        assert_eq!(r.segments[0].lines[0], vec![(16.0, 16.0), (48.0, 16.0)]);
        assert_eq!(r.segments[0].lines[1], vec![(960.0 + 2.5 * 32.0, 3.5 * 32.0)]);
    }

    #[test]
    fn unplaced_maps_are_counted_not_drawn() {
        let ds = world();
        let steps = vec![
            Step::Walk { map: MapIdx(2), tiles: vec![(0, 0), (1, 0)] },
            Step::Teleport { edge: 1, map: MapIdx(2), how: "x".into() },
            Step::MineHop { edge: 2 },
            Step::Walk { map: MapIdx(0), tiles: vec![(0, 0)] },
        ];
        let r = overview_polyline(&steps, &ds);
        assert_eq!(r.unplaced, 2, "the mine hop has no map and is not counted");
        assert_eq!(r.segments.len(), 1);
        assert_eq!(r.segments[0].lines.len(), 1);
    }
}
