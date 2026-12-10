# Wayfinder Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Route between any two walkable tiles of any two maps, drawn on the world map with a step sidebar and per-step local maps, with the player able to block a step and recalculate.

**Architecture:** The build flood-fills each map's walkable grid and emits a graph (exits and arrival spots as nodes; walking, map-change, teleport, door-swap and opaque-hop edges) plus per-map walkable bitmaps in a new `way` blob. `game-logic` runs flood-fill and Dijkstra over those types. The app loads the blob on the Wayfinder page only.

**Tech Stack:** Rust workspace (`dhayavar-model`, `dhayavar-data-build`, `dhayavar-game-logic`, `dhayavar-app`), Leptos CSR, postcard blobs, wasm-bindgen-test for browser tests.

**Spec:** `docs/superpowers/specs/2026-12-07-wayfinder-design.md`. Replaces task 16 of `docs/plans/2026-12-02-rust-frontend-rewrite.md` (task numbers here are W1-W11 so they do not clash).

## Global Constraints

- Walkability comes only from the game's `Walkable` tile layer (after applying solved tile swaps). Monsters and objects are never obstacles.
- Eight-way movement; each step costs 1 tile. Map changes and teleports cost 0. Corner and height rules are exactly what W1 finds in the game, not guesses.
- Everything is assumed solved; the player blocks edges by id to recalculate.
- Pitch-black mine = one opaque hop, one step, nothing drawn inside.
- Wayfinder data loads only on the Wayfinder page (first-load budget unchanged: `blob::FIRST_VISIT_BUDGET_GZ`).
- Pure logic in `game-logic` with native tests; page behaviour with browser tests (`cargo test -p dhayavar-app --target wasm32-unknown-unknown`). Native: `cargo test --workspace`.
- Bump `FORMAT_VERSION` in `crates/model/src/blob.rs` when a blob type changes shape.
- Commit messages: plain `feat:`/`fix:` style, no tool or personal-identity traces, author stays "Dhayavar Handbook". The owner said not to commit the spec and plan files themselves.

## Review Focus

- Start or end tile not walkable: "No path found" with a reason, no panic. (W7)
- Start equals end, or both on one map: empty route or a pure walk leg, no graph search needed. (W7)
- Start and end on one map but in different walkable regions: falls back to the graph via exits, or "No path found". (W7)
- Blocking the only route then unblocking: "No path found" then the original route returns. (W7, W9)
- A URL naming an unknown map, a tile outside the map, or a stale blocked-edge id: ignored with a visible note, no crash. (W8)
- An exit whose `place` does not exist on the target map: dropped with a build warning, never a dangling edge. (W4)
- A route through a map not on the world map: sidebar and local map work, overview shows a note. (W9)

## File Structure

- `crates/model/src/wayfinder.rs` (new): `WayData`, `WayMap`, `WayNode`, `WayEdge`, `EdgeKind`, `WalkBitmap` and blob codec. Registered in `lib.rs` and `blob.rs` (`BlobKind::Way`).
- `crates/game-logic/src/grid.rs` (new): `Grid` flood-fill and tile paths.
- `crates/game-logic/src/wayfinder.rs` (new): `find_route`, `Route`, `Step`.
- `crates/data-build/src/tmx.rs` (modify): parse `replace` objects and exit properties.
- `crates/data-build/src/waygrid.rs` (new): grid per map with solved swaps applied.
- `crates/data-build/src/waygraph.rs` (new): nodes, walking edges, map-change edges.
- `crates/data-build/src/wayextra.rs` (new): teleports, door-swap marks, mine hop.
- `crates/data-build/src/blob.rs`, `pipeline.rs`, `xtask/src/main.rs` (modify): write and report the `way` blob.
- `crates/app/src/pages/wayfinder/{mod,state,picker,sidebar,overview,leg}.rs` (new), `crates/app/src/data.rs` (modify: `use_way_data`).
- `crates/game-logic/src/routes.rs`, `crates/app/src/pages/mod.rs`, `crates/data-build/src/prerender.rs`, `crates/game-logic/src/seo.rs` (modify in W11).
- `docs/superpowers/notes/wayfinder-movement-rules.md` (new, W1).

---

### Task W1: Movement rules from the game

Research task; its note fixes three rules the rest of the plan depends on.

**Files:**
- Create: `docs/superpowers/notes/wayfinder-movement-rules.md`
- Test: `crates/data-build/tests/waygrid.rs` (created in W4; W1 only supplies its expected values)

**Interfaces:**
- Produces: a note answering, with the game source file and line for each: (a) may a diagonal step cut past a blocked tile; (b) how Mount Galmore (maps `galmore_*`) stops movement between tiles of different heights, and how to read it from a tile layer, property or script; (c) which tile the player lands on when arriving at a `place` rectangle; (d) which conditions on `replace` objects count as "solved" (including `requireNegation` pairs such as `height_up`/`height_down` in `elm_4f_1`). Also lists three Galmore tile pairs that must be non-crossable and three that must be crossable, as `(map id, x1, y1, x2, y2)`.

- [ ] **Step 1:** Read the game's movement code in the cached game checkout (`.cache/game/<commit>/AndorsTrail/`, the Java sources if present; otherwise fetch the upstream repo at the same commit) and the `galmore_*` maps. Write the note with the four answers and the six tile pairs.
- [ ] **Step 2:** If (b) is a script or conversation mechanism instead of a tile property, say in the note how W3 turns it into `blocked_moves` pairs.
- [ ] **Step 3:** Commit `docs: movement rules for the Wayfinder`.

### Task W2: Model types and the `way` blob

**Files:**
- Create: `crates/model/src/wayfinder.rs`
- Modify: `crates/model/src/lib.rs`, `crates/model/src/blob.rs` (`BlobKind::Way`, tag 3, name `"way"`)
- Test: `crates/model/src/wayfinder.rs` (unit tests)

**Interfaces:**
- Produces (all `Serialize, Deserialize, Clone, PartialEq, Debug`):
  - `pub struct WalkBitmap { pub width: u32, pub height: u32, pub bits: Vec<u8>, pub blocked_moves: Vec<(u32, u32)> }` with `pub fn is_walkable(&self, x: u32, y: u32) -> bool`. `blocked_moves` holds tile index pairs `(a, b)`, `a < b`, that cannot be crossed (from W1).
  - `pub type NodeId = u32; pub type EdgeId = u32;`
  - `pub struct WayNode { pub map: MapIdx, pub name: String, pub tile: (u32, u32), pub rect: MapRect, pub region: u32 }` (`tile` = arrival tile, `rect` = trigger area).
  - `pub enum EdgeKind { Walk, MapChange, Teleport { how: String }, DoorSwap { condition: String }, MineHop }`.
  - `pub struct WayEdge { pub id: EdgeId, pub from: NodeId, pub to: NodeId, pub cost: u32, pub kind: EdgeKind, pub blockable: bool }`.
  - `pub struct WayData { pub nodes: Vec<WayNode>, pub edges: Vec<WayEdge>, pub grids: Vec<WalkBitmap> /* parallel to Dataset::maps */ }` with `to_bytes`/`from_bytes` like `MapDetails`.

- [ ] **Step 1:** Tests `way_data_round_trips`, `wrong_kind_or_truncated_blob_is_an_error` (patterned on the `MapDetails` tests), and `bitmap_reports_walkable_and_out_of_range_tiles` (out of range returns `false`, never panics).
- [ ] **Step 2:** Run `cargo test -p dhayavar-model wayfinder`; expect FAIL (types missing).
- [ ] **Step 3:** Implement the types and `BlobKind::Way`; bump `FORMAT_VERSION`.
- [ ] **Step 4:** Run `cargo test -p dhayavar-model`; expect PASS. Commit `feat(model): wayfinder graph and walkable grid types`.

### Task W3: Grid flood-fill (game-logic)

**Files:**
- Create: `crates/game-logic/src/grid.rs`; modify `crates/game-logic/src/lib.rs` (`pub mod grid;`)
- Test: `crates/game-logic/src/grid.rs` unit tests

**Interfaces:**
- Consumes: `WalkBitmap` (W2); the corner rule from W1.
- Produces: `pub struct Grid<'a>(&'a WalkBitmap)`; `Grid::new(bitmap: &WalkBitmap) -> Grid`; `fn distances_from(&self, tile: (u32,u32)) -> Vec<Option<u32>>` (steps to every tile, `None` if unreachable; empty `Vec` entries all `None` if `tile` is not walkable); `fn path(&self, from: (u32,u32), to: (u32,u32)) -> Option<Vec<(u32,u32)>>` (shortest tile list including both ends); `fn regions(&self) -> Vec<u32>` (region id per tile, `u32::MAX` for unwalkable).

- [ ] **Step 1:** Tests: `straight_corridor_distance`, `diagonal_move_costs_one_step`, `corner_cutting_follows_w1_rule` (a 2x2 with one blocked tile; expected per W1), `blocked_move_pair_is_not_crossed` (a pair from `blocked_moves` splits two walkable neighbours), `unwalkable_start_gives_all_none`, `regions_split_two_rooms`, `path_endpoints_and_length_match_distance`. The six Galmore pairs from W1 are asserted in W4 (`galmore_height_pairs`), where real maps are loaded.
- [ ] **Step 2:** Run `cargo test -p dhayavar-game-logic grid`; expect FAIL.
- [ ] **Step 3:** Implement with a breadth-first search over the eight neighbours; ties in `path` break toward fewer turns (cosmetic, one extra assertion in `path_prefers_straight_runs`).
- [ ] **Step 4:** Run the tests; expect PASS. Commit `feat(game-logic): walkable grid flood-fill and tile paths`.

### Task W4: Walkable grids and exit nodes from the game data

**Files:**
- Modify: `crates/data-build/src/tmx.rs` (parse `replace` objects: name, rect, property map; keep `mapchange` properties `map` and `place`)
- Create: `crates/data-build/src/waygrid.rs`, `crates/data-build/src/waygraph.rs`; register in `lib.rs`
- Test: `crates/data-build/tests/waygrid.rs`, `crates/data-build/tests/waygraph.rs`

**Interfaces:**
- Consumes: `TmxMap`, `Grid`, `WayData` types.
- Produces:
  - `pub struct Replace { pub name: String, pub rect: MapRect, pub layer_changes: Vec<(String, String)>, pub require: Vec<(String, String)> }` on `TmxMap`.
  - `waygrid::walk_bitmap(map: &TmxMap) -> WalkBitmap`: reads the `Walkable` layer, applies solved `replace` swaps (rule from W1), fills `blocked_moves` (rule from W1).
  - `waygraph::build(raw: &RawGame, built: &Built, warnings: &mut Vec<Warning>) -> WayData`: one `WayNode` per `mapchange` object (arrival tile by the W1 rule, `region` from `Grid::regions`); `Walk` edges between nodes of the same region on one map (cost = `distances_from(arrival tile)` to the nearest tile in the other node's rect); `MapChange` edges (cost 0) from each node to the node named by its `map`/`place`.

- [ ] **Step 1:** Tests on real data: `unconnected_exits_get_no_walk_edge` (find a map where exit pairs A/B and C/D are in different regions, per the owner's example; assert A-B and C-D have walk edges and A-C has none), `every_map_change_edge_target_exists`, `missing_place_is_dropped_with_a_warning` (small fixture in `tests/fixtures`), `solved_door_opens_region` (a known door from `replace` objects joins two regions only when applied), `swap_pair_with_opposite_conditions_uses_w1_rule` (`elm_4f_1` height pair), `galmore_height_pairs` (the six pairs from W1: three non-crossable, three crossable).
- [ ] **Step 2:** Run `cargo test -p dhayavar-data-build waygr`; expect FAIL.
- [ ] **Step 3:** Implement `parse` extension, `walk_bitmap`, `build`. Missing target map or place: push a `Warning` and skip.
- [ ] **Step 4:** Run the tests; expect PASS. Commit `feat(data-build): walkable grids, exit nodes, walking and map-change edges`.

### Task W5: Teleports, door swaps, mine hop

**Files:**
- Create: `crates/data-build/src/wayextra.rs`
- Modify: `crates/data-build/src/waygraph.rs` (calls `wayextra::add`)
- Test: `crates/data-build/tests/wayextra.rs`

**Interfaces:**
- Consumes: `WayData` from `waygraph::build`; conversation rewards (`reward_type == "mapchange"`, `map_name`, `reward_id` as place, in `raw.rs`), script areas (`TmxMap.scripts`, phrase ids), `Replace` objects.
- Produces: `wayextra::add(data: &mut WayData, raw: &RawGame, built: &Built, warnings: &mut Vec<Warning>)`: adds `Teleport { how }` edges (from the script area's node region or phrase trigger tile to the destination node; `how` names the script area and phrase), flags every door-swap-gated and teleport edge `blockable`, and adds one `MineHop` edge from the pitch-black mine entrance to its exit with the typical walking cost measured over the mine's map chain.

- [ ] **Step 1:** Tests: `blackwater_teleport_has_an_edge` (a named Blackwater pair from the W1-independent reading of the 127 map-change rewards; the implementer picks one by hand and writes its ids into the test), `teleport_and_door_edges_are_blockable_walks_are_not`, `ratdom_route_exists_without_a_hand_written_list` (path between two Ratdom nodes with a door swap on the way), `mine_is_a_single_hop` (no `Walk` or `MapChange` edge connects a `bwmfill*` or `ratdom_bwm1` map to the rest except through the hop).
- [ ] **Step 2:** Run `cargo test -p dhayavar-data-build wayextra`; expect FAIL.
- [ ] **Step 3:** Implement. Start from the 127 map-changing conversation effects; for each, decide reachability by whether a phrase trigger or NPC exists that can reach it, and record skipped ones as warnings (`teleport not reachable: <phrase>`). Read `rnd_bwm7` and decide the mine map set; write the decision at the top of `wayextra.rs`.
- [ ] **Step 4:** Run the tests; expect PASS. Commit `feat(data-build): teleport, door-swap and mine-hop edges`.

### Task W6: Write the blob

**Files:**
- Modify: `crates/data-build/src/blob.rs`, `crates/data-build/src/pipeline.rs` (`Built.way: WayData`), `xtask/src/main.rs` (size report names `way` among data blobs; not counted in the first visit)
- Test: `crates/data-build/tests/site.rs`

**Interfaces:**
- Produces: `dist/data/way.<hash>.bin.gz` listed in the manifest; `blob::read_way(dir: &Path) -> Result<WayData, ...>`.

- [ ] **Step 1:** Test `site_data_includes_a_way_blob_that_decodes` (extend the existing site test), `way_blob_is_not_in_the_first_visit_total` (extend `size_report_groups_files_and_counts_the_first_visit`).
- [ ] **Step 2:** Run; expect FAIL. **Step 3:** implement. **Step 4:** run `cargo test --workspace`; expect PASS. Record the blob's gzip size in `docs/PROGRESS.md`; if above 600 KB, say so there and stop for the owner. Commit `feat(data-build): write the way blob`.

### Task W7: Route search (game-logic)

**Files:**
- Create: `crates/game-logic/src/wayfinder.rs`; modify `lib.rs`
- Test: `crates/game-logic/tests/wayfinder.rs` (synthetic `WayData`) and `crates/data-build/tests/wayroutes.rs` (real data)

**Interfaces:**
- Consumes: `WayData`, `Grid`.
- Produces:
  - `pub struct Place { pub map: MapIdx, pub tile: (u32, u32) }`
  - `pub enum Step { Walk { map: MapIdx, tiles: Vec<(u32,u32)> }, MapChange { edge: EdgeId, from_map: MapIdx, to_map: MapIdx }, Teleport { edge: EdgeId, map: MapIdx, how: String }, DoorSwap { edge: EdgeId, map: MapIdx, condition: String }, MineHop { edge: EdgeId } }`
  - `pub enum RouteError { StartNotWalkable, EndNotWalkable, NoPath }`
  - `pub fn find_route(data: &WayData, start: Place, end: Place, blocked: &HashSet<EdgeId>) -> Result<Vec<Step>, RouteError>`: flood-fill from `start` and `end` to link them to nodes, Dijkstra over non-blocked edges; same-region same-map start and end return one `Walk` step.

- [ ] **Step 1:** Synthetic tests: `same_map_same_region_is_one_walk`, `start_equals_end_is_one_tile_walk`, `start_not_walkable_errors`, `end_not_walkable_errors`, `different_regions_same_map_goes_via_exits_or_no_path`, `blocking_the_only_edge_gives_no_path_and_unblocking_restores`, `blocked_alternative_is_taken`, `zero_cost_cycle_terminates`. Real-data tests: `random_pairs_in_one_map_match_flood_fill` (20 pairs, seeded), `known_blackwater_route_uses_the_teleport`, `mine_appears_as_one_step`.
- [ ] **Step 2:** Run `cargo test -p dhayavar-game-logic wayfinder`; expect FAIL.
- [ ] **Step 3:** Implement with `BinaryHeap`; walking legs are re-expanded into tiles by `Grid::path` after the search, so the search itself only sees node costs.
- [ ] **Step 4:** Run; expect PASS. Commit `feat(game-logic): shortest route over the way graph`.

### Task W8: Page state, data loading, pickers

**Files:**
- Create: `crates/app/src/pages/wayfinder/{mod,state,picker}.rs`; modify `crates/app/src/data.rs` (`WayDataResource`, `use_way_data`, `way_data_resource_from`, patterned on `use_map_details`), `crates/app/src/pages/mod.rs`
- Test: `crates/app/tests/wayfinder.rs`, plus native tests of `state` in `crates/app/src/pages/wayfinder/state.rs`

**Interfaces:**
- Produces: `pub struct WayQuery { pub start: Option<(String, u32, u32)>, pub end: Option<(String, u32, u32)>, pub blocked: Vec<u32> }` with `WayQuery::from_search(&str) -> (WayQuery, Vec<String> /* notes about ignored parts */)` and `to_search(&self) -> String`; component `WayfinderPage`; `TilePicker(map: Signal<Option<String>>, tile: RwSignal<Option<(u32,u32)>>)` (shows the local map image, click sets the tile).

- [ ] **Step 1:** Native tests: `query_round_trips`, `unknown_map_tile_out_of_range_and_stale_edge_are_ignored_with_notes`, `blocked_list_is_sorted_and_deduplicated`. Browser tests: `page_loads_way_data_only_when_opened`, `picking_start_and_end_updates_the_url`.
- [ ] **Step 2:** Run; expect FAIL. **Step 3:** implement. **Step 4:** run native and browser tests; expect PASS. Commit `feat(app): Wayfinder page state, data loading and tile pickers`.

### Task W9: Sidebar and blocking

**Files:**
- Create: `crates/app/src/pages/wayfinder/sidebar.rs`; modify `mod.rs`
- Test: `crates/app/tests/wayfinder.rs`

**Interfaces:**
- Consumes: `find_route`, `WayQuery`.
- Produces: `Sidebar(steps: Signal<Vec<Step>>, blocked: RwSignal<Vec<u32>>, selected: RwSignal<Option<usize>>)`; each step renders a label (walk: "Walk N tiles in <map>"; map change; teleport with `how`; door swap with its condition name linked to the condition page; mine hop: "pitch-black mine: the route changes each playthrough"); blockable steps have a "doesn't work for me" button; blocked edges are listed with "undo"; "No path found" and the start/end-not-walkable messages.

- [ ] **Step 1:** Browser tests: `route_lists_steps_in_order`, `blocking_a_step_reroutes`, `blocking_the_only_route_shows_no_path_and_undo_restores_it`, `mine_hop_is_one_step_with_the_notice`, `only_blockable_steps_have_the_button`.
- [ ] **Step 2-4:** fail, implement, pass. Commit `feat(app): Wayfinder step sidebar and blocking`.

### Task W10: Overview and per-step map

**Files:**
- Create: `crates/app/src/pages/wayfinder/{overview,leg}.rs`; modify `mod.rs`; reuse `Viewport` and `layout_segment` from `pages/maps`
- Test: `crates/app/tests/wayfinder.rs`, native tests in `overview.rs`

**Interfaces:**
- Produces: `fn overview_polyline(steps: &[Step], ds: &Dataset) -> Vec<Vec<(f64,f64)>>` (one polyline per segment, in world-map coordinates, from each walk leg's map position plus the tile offset; maps not in a segment are skipped and counted); `Overview(...)` draws the segment(s) with the route over them and a note "N steps are on maps that are not on the world map"; `Leg(step: Step)` shows the local map image with the leg's tile path drawn, opened when a sidebar entry is selected.

- [ ] **Step 1:** Native: `polyline_uses_map_position_and_tile_offset`, `unplaced_maps_are_counted_not_drawn`. Browser: `overview_draws_the_route_over_the_world_map`, `clicking_a_step_opens_its_map_with_the_leg`, `step_on_an_unplaced_map_shows_the_note_and_still_opens_its_map`.
- [ ] **Step 2-4:** fail, implement, pass. Commit `feat(app): Wayfinder overview and per-step map`.

### Task W11: Ship it

**Files:**
- Modify: `crates/game-logic/src/routes.rs` (put the Wayfinder `NAV` entry and Home tile back), `crates/app/src/pages/home.rs`, `crates/data-build/src/prerender.rs` (a Wayfinder landing page, in the sitemap), `crates/game-logic/src/seo.rs`, `crates/app/sw.js` (cache the `way` blob like the other data blobs), `docs/PROGRESS.md`
- Test: existing route, prerender and service-worker tests, extended

- [ ] **Step 1:** Tests: `wayfinder_is_in_the_nav_and_home_tiles`, `prerender_writes_a_wayfinder_page_in_the_sitemap`, `service_worker_caches_the_way_blob`.
- [ ] **Step 2-4:** fail, implement, pass. Run `cargo test --workspace` and the browser tests. Build with `cargo xtask site --fetch` and check by hand: a Brightport to Blackwater route, the owner's unconnected-exits example, blocking a step, the mine hop. Record results and the `way` blob size in `docs/PROGRESS.md`. Commit `feat: ship the Wayfinder`.
