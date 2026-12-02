# Dhayavar Handbook: Rust Frontend Rewrite Implementation Plan


**Goal:** Build **Dhayavar Handbook** (the new Andor's Trail wiki) as a Rust/WASM single-page app backed by a build-time Rust data pipeline, with feature parity (minus faction check and the Categories page) and the Pixel-Brutalist look.

**Architecture:** A Cargo workspace. `xtask` reads the game's resource files, `data-build` parses and cross-links them into one `Dataset` written as gzip blobs, and renders maps and the icon atlas. A Leptos CSR app (built with Trunk) fetches the blobs and renders the pages. `game-logic` holds everything that must be unit-testable natively and shared by both sides: formulas, effect sentences, quest lane layout, wayfinder, build codec and the optimizer.

**Tech Stack:** Rust (stable), Leptos (CSR), Trunk, wasm-bindgen / web-sys, serde + postcard, flate2 + zopfli, rayon, image, wgpu (WebGPU), wasm-bindgen-test.

**Spec:** `docs/specs/2026-12-02-rust-frontend-rewrite-design.md` (read it first; page behaviour is defined there, item numbers 1-10). Mockups: `docs/design/mockups/`. Research scripts: `docs/research/`.

## Global Constraints

- No JS application code (no hand-written `.js` in the shipped app); everything in Rust. Only generated wasm-bindgen glue is allowed.
- One dataset only, tracking the latest game master. No stable/dev split, no `/dev` route, no dataset switcher.
- Path routes via the History API (`/items`, `/monsters/wolf`), never hash routes (search engines ignore fragments). Hosted on Netlify as static files; keep the output host-agnostic. Default code paths must not need cross-origin isolation (no `SharedArrayBuffer`); COOP/COEP via `_headers` is an opt-in experiment.
- Name: **Dhayavar Handbook** everywhere (workspace `dhayavar-handbook`, nav brand, `<title>` pattern `<page> · <section> · Dhayavar Handbook`, manifest, footer with an "unofficial fan site for Andor's Trail" note).
- Footer on every page carries an "unofficial fan site, not affiliated with or endorsed by the Andor's Trail team" notice and a link to `/credits`.
- Contact: the only contact info anywhere on the site (pages, meta, JSON-LD, manifest, README) is `t7vjbfsa@anonaddy.com`, from one constant `CONTACT_EMAIL`; no other emails, phone numbers, names or social handles; the build fails if another email-like string is found in `dist/`.
- SEO: every page has prerendered HTML with unique title/description, canonical, Open Graph and JSON-LD breadcrumbs; `sitemap.xml` and `robots.txt` generated; quest meta descriptions contain no story text; calculator `?b=` URLs are `noindex` and canonicalize to `/calculator`.
- Look: Pixel-Brutalist (cream paper, 2-3px black borders, offset hard shadows, monospace, yellow accent `#ffd84a`, `image-rendering: pixelated` icons). All colors/sizes are CSS variables.
- Every table has a sticky header (and a sticky name column) while scrolling.
- First visit shows a full-screen spoiler gate that must be acknowledged; no per-section spoiler tags.
- Nav (flat, in this order): Items, Monsters, NPCs, Conditions, Quests, Maps, Calculator, Wayfinder, plus global search (Ctrl/Cmd+K). Footer: game version, Play Store and forum links.
- Perf budget: main WASM + core data blob under ~1 MB gzipped on first visit (measured, reported by `cargo xtask site`); release profile `opt-level="z"`, `lto=true`, `panic="abort"`, `wasm-opt -Oz`; content-hashed filenames.
- Optimizer and formulas must match the old engine beyond float tolerance (1e-9 relative). Old repo for reference: `../andors-trail-wiki`.
- Base64 build format is `base64(UTF-8 JSON {build, opponentId, optimizerConfig, hordeConfig})`, compatible with old links (`?b=`); new exports add optional `v`.
- Game data source: game repo `AndorsTrailRelease/andors-trail`, resources under `AndorsTrail/res/{raw,values,xml,drawable}` (verified 2026-12-02; the old CI used a different path, so re-verify when fetching). Enumerate files from `values/loadresources.xml` like the old app.
- Tests: native `cargo test` for logic; `wasm-pack test --headless --chrome` for DOM behaviour. Commit after every task.

## Review Focus

1. Importing a base64 build that references an item/monster/condition id removed from the game: loads the rest and shows a notice listing the dropped ids (tests in Tasks 18-19).
2. A quest stage with no recovered prerequisite: still rendered (on the main lane in numeric order), never dropped or panicking; the build warns (Tasks 5 and 14).
3. Spoiler gate: opening a deep link (e.g. `/quests/andor`) as a first-time visitor shows the gate over it; `localStorage` unavailable (private mode) shows the gate each visit without crashing, and the content stays in the DOM and in the prerendered HTML (Tasks 10, 23).
4. Tables with zero rows or a filter that matches nothing show an empty state, keep the sticky header, and a 1,900-row list scrolls without jumping (Task 11).
5. No WebGPU, no module workers, or a worker that errors: the optimizer falls back down GPU -> pool -> single thread and says which engine ran (Tasks 20-22).

---

## Phase A: Repo and data pipeline

### Task 1: Workspace scaffold

**Files:** Create `Cargo.toml` (workspace), `rust-toolchain.toml`, `.cargo/config.toml` (alias `xtask`), `.gitignore`, `crates/{model,data-build,game-logic,app}/`, `xtask/`, `crates/app/{index.html,Trunk.toml,src/main.rs}`, `.github/workflows/ci.yml`.
**Interfaces:** Produces the five crates with empty libs; `cargo xtask` runs; `trunk build` in `crates/app` emits `dist/index.html`.

- [ ] **Step 1:** `git init`; name the workspace `dhayavar-handbook` (crate names `dhayavar-model`, `dhayavar-data-build`, `dhayavar-game-logic`, `dhayavar-app`, `xtask`); add `wasm32-unknown-unknown` target; `cargo install trunk wasm-opt` (record versions in `README.md`).
- [ ] **Step 2:** Write one smoke test per crate (`assert_eq!(2 + 2, 4)` style placeholder is not allowed; test `game_logic::VERSION` is non-empty) and `wasm_bindgen_test` in `app` asserting the mount node exists.
- [ ] **Step 3:** Scaffold crates; Leptos hello page mounted to `<body>`; CI runs `cargo test --workspace` and `trunk build`.
- [ ] **Step 4:** Run `cargo test --workspace` (pass) and `trunk build --release` (dist exists).
- [ ] **Step 5:** Commit `chore: workspace scaffold`.

### Task 2: Model types

**Files:** `crates/model/src/{lib,ids,items,actors,conditions,quests,maps,dataset}.rs`.
**Interfaces:** Produces `ItemIdx, ActorIdx, CondIdx, QuestIdx, MapIdx, DroplistIdx` (newtype `u32`, `Serialize/Deserialize`), structs `Item, ItemCategory, Actor, Condition, Droplist, Quest, QuestStage, MapMeta, Segment`, `EffectSet { equip, hit, hit_received, kill, use_ }`, `Dataset { items, categories, actors, conditions, droplists, quests, maps, segments, groups, version: String, search: SearchIndex }`, `Dataset::to_bytes(&self)->Vec<u8>` / `Dataset::from_bytes(&[u8])->Result<Dataset,_>` (postcard). Backlinks are fields (`Item.dropped_by: Vec<DropRef>`, `Condition.applied_by: Vec<AppliedBy>`, `Actor.locations: Vec<MapIdx>`, ...). `Actor::kind() -> ActorKind {Monster, Npc}` (Monster iff `max_hp>0 || attack_chance>0`).

- [ ] **Step 1:** Tests: `dataset_roundtrips_through_postcard`, `actor_kind_is_monster_iff_has_combat_stats` (4 cases incl. both zero), `idx_types_are_not_interchangeable` (compile-fail comment, not a test).
- [ ] **Step 2:** Run (fail), implement types, run (pass), commit `feat(model): dataset types`.

### Task 3: Raw loaders

**Files:** `crates/data-build/src/{lib,raw,load}.rs`; fixtures `crates/data-build/tests/fixtures/` (copy a small real slice: `loadresources.xml`, one each of items/monsters/conditions/droplists/conversations/quests JSON, `worldmap.xml`, two `.tmx`).
**Interfaces:** Produces `load::load_raw(game_dir:&Path) -> Result<RawGame, LoadError>` where `RawGame` holds the parsed raw structs per file kind; `load::fetch_game(dest:&Path, git_ref:Option<&str>)` downloads the repo tarball and extracts `AndorsTrail/res` (used by xtask/CI). Duplicate ids across files are kept and reported as `Warning::DuplicateId`.

- [ ] **Step 1:** Tests: `loads_every_file_listed_in_loadresources`, `duplicate_monster_id_yields_warning_not_error`, `malformed_json_names_the_file`.
- [ ] **Step 2-4:** Implement with serde (`#[serde(default)]` everywhere; unknown fields ignored), run, commit `feat(data-build): raw loaders`.

### Task 4: Linking

**Files:** `crates/data-build/src/link.rs`, `warnings.rs`.
**Interfaces:** Consumes `RawGame`. Produces `link::link(raw: RawGame) -> (Dataset, Vec<Warning>)`. Reproduces old `Main.linkTemp()` joins: item->category/droplists/conversations, monster->droplist/spawn groups/conversation, condition applied-by (hit/hit-received/kill/use/equip, with target/source, chance, magnitude, duration) and cured-by (magnitude 0 = clears), NPC shop stock (price, sell = price with -15% modifier via `game_logic::cost`), `Actor.locations`.

- [ ] **Step 1:** Tests on fixtures: `item_lists_every_monster_that_drops_it`, `condition_applied_by_records_trigger_target_chance_duration`, `clearing_entries_become_cured_by`, `npc_without_droplist_has_no_shop`, `unresolved_droplist_id_warns_and_does_not_panic`.
- [ ] **Step 2-4:** Implement; run; commit.

### Task 5: Quest graphs, hostility, "gives via quests"

**Files:** `crates/data-build/src/{quests,conversation}.rs`; `crates/model/src/quests.rs` gains `QuestGraph { nodes: Vec<StageNode>, edges: Vec<(u32,u32)> }`, `StageNode { progress, text, xp, finishes, set_by: Vec<SetBy>, needs: Vec<Need> }`.
**Interfaces:** Produces `quests::build_graphs(&RawGame, &Linked) -> (Vec<QuestGraph>, Vec<Warning>)`, `Actor.can_turn_hostile: Vec<ActorIdx>` (monster entries to link: itself on an `F` reply, or monsters of a `spawnAll` target), `Item.given_by_quests: Vec<(QuestIdx, ActorIdx)>`, `Quest.starts_with: Option<ActorIdx>`. Edges: a reply requiring `questProgress A` (non-negated) whose reachable phrases (depth <= 6) reward `questProgress B` gives A->B; also from map scripts and kill/item requirements. `Warning::StageWithoutPrerequisite{quest,progress}` for each stage with no incoming edge except the quest's first stage.

- [ ] **Step 1:** Tests (fixtures from `docs/research/` data): `andor_stage_72_forks_to_80_110_128`, `leta_can_turn_hostile_via_F_reply`, `brightport_gunfrykstill_links_spawned_guards`, `stage_without_prerequisite_warns`, `quest_with_two_finishing_stages_has_two_endings`.
- [ ] **Step 2-4:** Implement (port logic from `docs/research/quest-branch-inference.js` and `npc-hostility-analysis.js`); run; commit.
- [ ] **Step 5:** Run the pipeline against the full fetched game data and record the count of `StageWithoutPrerequisite` warnings in the commit message. If non-zero for quests the owner said are complete, extend sources (map scripts, kills, items) before moving on.

### Task 6: Maps and segments data

**Files:** `crates/data-build/src/{tmx,worldmap,groups}.rs`; `crates/data-build/groups.toml`.
**Interfaces:** Produces `tmx::parse(xml:&str) -> Result<TmxMap,_>` (layers base64+zlib decoded via `flate2`, object groups: spawn zones with spawn-group id, signs, containers, scripts, mapchange exits with target map and place), `worldmap::parse(xml:&str)->Vec<Segment>`, `groups::assign(&[Segment], &GroupsConfig)->Vec<MapGroup>`. `groups.toml` encodes spec item 7: families Undertell, Ratdom, Elm Mine, Lost Mine, Blackwater, Island caves (with level tab labels), flat single areas list, `world1` = Overworld. Unlisted segments fall into "Other areas" with a warning.

- [ ] **Step 1:** Tests: `parses_layer_data_from_fixture_tmx`, `worldmap_has_46_segments_and_world1_is_567_maps` (full-data test, `#[ignore]` unless `AT_GAME_DIR` set), `elm_mine_and_lost_mine_are_separate_groups`, `unlisted_segment_goes_to_other_with_warning`, `maps_in_no_segment_are_listed_as_unplaced`.
- [ ] **Step 2-4:** Implement; run; commit.

### Task 7: Formulas (game-logic)

**Files:** `crates/game-logic/src/{cost,exp}.rs`; `crates/game-logic/tests/vectors/{cost,exp}.json` generated from the old repo by `docs/research/gen-vectors.mjs` (new script: runs old `CostCalculator.jsx`/`ExpCalculator.jsx` logic in Node over every item/monster of the fetched data and writes input/expected pairs).
**Interfaces:** Produces `cost::item_cost(&Item)->u32`, `cost::with_modifier(cost:u32, modifier:f64)->u32`, `exp::monster_exp(&Actor)->u32`.

- [ ] **Step 1:** Tests: `item_cost_matches_old_site_for_every_vector`, `monster_exp_matches_old_site_for_every_vector` (read the JSON vectors).
- [ ] **Step 2-4:** Generate vectors, implement, run, commit. Link `link::link` to these functions.

### Task 8: Blob writer, search index, atlas

**Files:** `crates/data-build/src/{blob,search,atlas}.rs`.
**Interfaces:** Produces `blob::write(&Dataset, out:&Path)->Manifest { files: Vec<{name_hashed, bytes_gz, bytes_raw}>, version }` (core blob + lazily loaded blobs for map object data and conversation text; zopfli gzip; names contain a content hash), `search::build(&Dataset)->SearchIndex` with `SearchIndex::query(&self, q:&str, limit:usize)->Vec<Hit{kind,idx,name}>` (prefix and substring, case-insensitive), `atlas::build(game_dir, out)->AtlasMap { cell_of: HashMap<IconId,(u16,u16)> }` (packs the used 32x32 sprites into one PNG/WebP).

- [ ] **Step 1:** Tests: `manifest_names_change_when_content_changes`, `core_blob_roundtrips_to_identical_dataset`, `search_finds_prefix_and_substring_case_insensitively`, `atlas_contains_every_icon_referenced_by_dataset`.
- [ ] **Step 2-4:** Implement; run; commit.

### Task 9: Map renderer and xtask commands

**Files:** `crates/data-build/src/render.rs`; `xtask/src/main.rs`.
**Interfaces:** Produces `render::render_map(&TmxMap, &Tilesheets)->RgbaImage`, `render::render_all(maps, out, cache_dir)` (rayon; WebP lossless via `image`; cache keyed by hash of TMX content + tilesheet content; skips unchanged), and xtask subcommands `data`, `maps`, `site` (all steps then `trunk build --release` and a size report), `serve`, each accepting `--game-dir <path>` or `--fetch`.

- [ ] **Step 1:** Tests: `rendering_fixture_map_is_deterministic` (hash of pixels), `unchanged_map_is_skipped_on_second_run`, `changing_one_tilesheet_rerenders_only_dependent_maps`.
- [ ] **Step 2-4:** Implement; run; then time a full render of all 1,324 maps and record the time in the commit message (old: ~27 min).
- [ ] **Step 5:** `cargo xtask site --fetch` produces `dist/` and prints sizes against the budget. Commit.

---

## Phase B: App shell

### Task 10: Look, shell, spoiler gate, search palette

**Files:** `style/app.css` (tokens + base + components), `crates/app/src/{main,shell,nav,footer,spoiler,palette,data}.rs`, `crates/app/src/pages/credits.rs`.
**Interfaces:** Produces path-based `AppRouter` (History API; internal `<a href>` links intercepted), brand text "DHAYAVAR HANDBOOK" in the nav, `data::use_dataset() -> Resource<Rc<Dataset>>` (fetches manifest, core blob via `DecompressionStream('gzip')`, decodes), `SpoilerGate` component (localStorage key `at-spoiler-ack-v1`; in-memory fallback when storage throws), `Palette` (Ctrl/Cmd+K, queries `Dataset.search`, Enter navigates), nav links in the spec order. `Route::Credits` (path `/credits`) is part of the `Route` enum; the footer links to it (not in the nav). `CreditsPage` content is specified in the spec section "Credits and fan-site notice".

- [ ] **Step 1:** Browser tests: `footer_shows_unofficial_fan_site_notice_on_every_page`, `credits_page_links_game_and_graphics_contributors`, `gate_shows_on_first_visit_over_deep_link`, `gate_dismiss_persists_in_storage`, `gate_does_not_crash_when_storage_throws`, `palette_opens_on_ctrl_k_and_navigates_on_enter`.
- [ ] **Step 2-4:** Implement; run `wasm-pack test --headless --chrome`; commit.

### Task 11: DataTable component

**Files:** `crates/app/src/table/{mod,virtual_window,sort,filter,columns}.rs`.
**Interfaces:** Produces `virtual_window::window(scroll_top:f64, viewport_h:f64, row_h:f64, total:usize, overscan:usize)->Range<usize>` (pure), `DataTable<T>` props `rows: Signal<Vec<T>>`, `columns: Vec<Column<T>>` with `ColumnGroup`, `on_row_click`, `selected: Signal<Option<usize>>`, sticky header and sticky first column, sortable/filterable, empty state.

- [ ] **Step 1:** Native tests: `window_never_exceeds_total`, `window_includes_overscan_both_sides`, `window_for_zero_rows_is_empty`; browser tests: `header_stays_visible_after_scrolling_1000px` (compare header `getBoundingClientRect().top` before/after), `zero_rows_shows_empty_state_and_header`, `filter_matching_nothing_shows_empty_state`, `1900_rows_render_fewer_than_100_dom_rows`.
- [ ] **Step 2-4:** Implement; run; commit.

### Task 12: Detail pattern (drawer + full page) and icons

**Files:** `crates/app/src/{detail,icon}.rs`.
**Interfaces:** Produces `DetailRoute<T>` wiring: list route `/items`, drawer and full page both at `/items/<id>` (same canonical URL), toggled by UI state (spec item 3: same URL, drawer vs full is UI state), `Icon{ id: IconId, size }` using the atlas cell as a CSS background.

- [ ] **Step 1:** Browser tests: `row_click_opens_drawer_and_sets_hash`, `list_scroll_and_sort_survive_drawer_open_close`, `open_full_page_hides_list`, `unknown_id_shows_not_found`.
- [ ] **Step 2-4:** Implement; run; commit.

---

## Phase C: Pages

### Task 13: Home, Items, Monsters

**Files:** `crates/app/src/pages/{home,items,monsters}.rs`, `crates/game-logic/src/effects.rs`.
**Interfaces:** Produces `effects::describe(&EffectSet, &Dataset, Perspective)->Vec<EffectGroup{trigger:String, lines:Vec<String>}>` (sentences like "25% chance: gives you Bleeding x1 for 5 rounds"; Monster perspective omits "when it kills you"); Items page: category tabs (Potions tab with its own columns), column groups Combat / Resist-Max / Economy / All, category header line from `ItemCategory`; Monsters page: filters (type, found-in-map), drawer with Effects, Drops (numeric chance, gold range), Found in (map links); Home per spec item 1; router also redirects `/categories` to `/items` (spec item 8) and tests it (`categories_route_redirects_to_items`).

- [ ] **Step 1:** Native tests: `describe_formats_chance_target_condition_magnitude_duration`, `monster_perspective_has_no_kill_group`, `clearing_effect_reads_as_clears`; browser tests: `items_tabs_switch_columns`, `monster_drawer_lists_drops_with_percent`, `home_tiles_show_counts`.
- [ ] **Step 2-4:** Implement; run; commit.

### Task 14: NPCs, Conditions, Quests

**Files:** `crates/app/src/pages/{npcs,conditions,quests}.rs`, `crates/game-logic/src/lanes.rs`.
**Interfaces:** Produces `lanes::layout(&QuestGraph)->Vec<LaneRow{ lane:u8, node:u32, top:bool, bottom:bool, pass:Vec<u8>, fork_to:Vec<u8>, merge_from:Vec<u8> }>` (stages with no incoming edge are placed on lane 0 in numeric progress order; endings each get an end row at their lane tip; long runs collapsible); NPCs: Shop table with headers (Item, Price, Sell), Gives (item + the quest), hostile badge linking monster pages; Conditions: Effect sentence column, badges, Applied by / Cured by; Quests: list and graph page, no stage numbers shown.

- [ ] **Step 1:** Native tests: `layout_linear_quest_uses_one_lane`, `layout_fork_and_merge_rows_match_expected_connectors` (the Andor-style fork/merge sample), `layout_two_endings_make_two_end_rows`, `layout_orphan_stage_stays_on_lane_zero_in_order`; browser tests: `npc_shop_table_has_price_and_sell_headers`, `npc_hostile_badge_links_to_monster`, `quest_page_shows_no_stage_numbers`.
- [ ] **Step 2-4:** Implement; run; commit.

### Task 15: Maps pages

**Files:** `crates/app/src/pages/maps/{global,local,panel,viewport}.rs`.
**Interfaces:** Produces `Viewport` (pan/zoom with pointer + wheel, `fit(bounds)`, `center_on(x,y)`; math in a pure `viewport_math` module), global page (segment tiles, hover summary, find-a-map, "Separate maps" panel from `Dataset.groups`, cave-entrance markers), local page (pre-rendered WebP + markers for spawn zones/NPCs/containers/signs/exits, no side panel, `/maps/<id>?focus=<marker>` highlights and centers).

- [ ] **Step 1:** Native tests: `zoom_keeps_cursor_point_fixed`, `fit_centers_bounds`, `center_on_clamps_to_map`; browser tests: `panel_lists_undertell_levels_as_tabs`, `focus_param_highlights_marker`, `unplaced_map_reachable_via_search`.
- [ ] **Step 2-4:** Implement; run; commit.

### Task 16: Wayfinder

**Files:** `crates/game-logic/src/wayfinder.rs`, `crates/game-logic/data/ratdom_edges.rs`, `crates/app/src/pages/wayfinder.rs`.
**Interfaces:** Produces `wayfinder::Graph::new(edges:&[Edge], extra:&[(String,String)])`, `Graph::shortest_path(from,to)->Vec<Step{from,to,direction:Direction}>`, `Direction` (8 compass points, `FallDown`, `Unknown`) with labels as in the old `DIRECTION_LABELS`; edges ported verbatim from `../andors-trail-wiki/src/utils/wayfinderGraph.js` (including the `ratdom_maze_657 -> ratdom_maze_666_up` entry, direction `Unknown`). Page: searchable start/end selects, points-of-interest buttons, door 533/545 switches, Find path, step list with map links, "No path found". No visualization.

- [ ] **Step 1:** Native tests (expected values computed by running the old JS over 20 random node pairs and stored in `tests/vectors/wayfinder.json`): `paths_match_old_site_vectors`, `fall_down_edge_is_one_way`, `opening_door_533_adds_route`, `unknown_node_returns_empty`.
- [ ] **Step 2-4:** Implement; run; commit.

---

## Phase D: Calculator and optimizer

### Task 17: Combat engine into game-logic

**Files:** copy `../andors-trail-wiki/rust/optimizer-core/src/*` into `crates/game-logic/src/combat/`; remove `wasm-bindgen`/`js-sys` from that module; add `combat::adapter::{player_from_build, monster_from_actor}`.
**Interfaces:** Produces `combat::compute_summary(&Build, &Actor, &Dataset, Option<Horde>)->CombatSummary { damage_per_turn, turns_to_kill, hp_change_per_turn, hp_change_per_kill, ... }`, `combat::resolve_player_stats(&Build,&Dataset)->Result<PlayerStats,StatError>`.

- [ ] **Step 1:** Carry over the old crate's `#[test]`s; add `summary_matches_old_js_vectors` using vectors from the old `computeCombatSummary` over 30 builds x 5 monsters (generated by a Node script like Task 7), tolerance 1e-9.
- [ ] **Step 2-4:** Port, run, commit.

### Task 18: Build codec

**Files:** `crates/game-logic/src/codec.rs`, `tests/vectors/old_links.json`.
**Interfaces:** Produces `encode_build(&Payload, v:u8)->String`, `decode_build(&str, &Dataset)->DecodeResult { payload, dropped: Vec<DroppedRef> }` (accepts bare base64 or a URL containing `?b=`; percent-decoding handled), errors `CodecError::{NotBase64, NotJson, Empty}`.

- [ ] **Step 1:** Tests: `old_site_link_payloads_decode` (3 real links from the old app), `roundtrip_is_identity`, `removed_ids_are_dropped_and_reported`, `full_url_input_is_accepted`, `garbage_input_gives_not_base64_error`, `utf8_names_survive`.
- [ ] **Step 2-4:** Implement; run; commit.

### Task 19: Calculator Build tab

**Files:** `crates/app/src/pages/calculator/{mod,build_tab,level,equipment,skills,conditions,results,share}.rs`.
**Interfaces:** Page state in one `RwSignal<CalcState>` synced to the URL query via `codec`; slot-grid equipment picker (searchable select per slot), Results card pinned (`position: sticky`), Copy link, Export (shows base64 + copy) and Import (paste box; shows dropped-ids notice).

- [ ] **Step 1:** Browser tests: `changing_weapon_updates_damage_per_turn`, `results_card_stays_pinned_on_scroll`, `copy_link_contains_b_param`, `import_of_old_link_loads_build`, `import_with_removed_id_shows_notice_listing_it`.
- [ ] **Step 2-4:** Implement; run; commit.

### Task 20: Optimizer (single-thread WASM in a worker)

**Files:** `crates/game-logic/src/optimizer/{mod,search,config}.rs`, `crates/opt-worker/` (second Trunk entry, worker target), `crates/app/src/pages/calculator/optimizer_tab.rs`.
**Interfaces:** Produces `trait Engine { fn name(&self)->&'static str; fn run(&mut self, req:OptRequest, progress:&dyn Fn(Progress))->Vec<BuildResult>; }`, `SingleThreadEngine`, `EngineRunner` (spawns the worker via `web_sys::Worker`, typed messages with serde, cancel). UI: settings, Run/Cancel, progress + builds/s, engine badge, Top builds with Apply.

- [ ] **Step 1:** Native tests: `top10_matches_old_engine_on_fixed_seed_vectors`, `cancel_stops_within_one_batch`, `locked_slot_is_never_changed`, `excluded_item_never_appears`; browser test: `apply_loads_result_into_build_tab`.
- [ ] **Step 2-4:** Implement; run; commit.

### Task 21: Worker pool

**Files:** `crates/game-logic/src/optimizer/shard.rs`, `crates/app/src/optimizer/pool.rs`.
**Interfaces:** Produces `shard::split(req:&OptRequest, n:usize)->Vec<OptRequest>` (shards the weapon/shield dimension, deterministic) and `merge(Vec<Vec<BuildResult>>)->Vec<BuildResult>` (top 10), `PoolEngine { workers: usize }` (default `navigator.hardwareConcurrency - 1`, min 1), falling back to `SingleThreadEngine` if a worker fails to start.

- [ ] **Step 1:** Tests: `shards_cover_the_whole_space_without_overlap`, `merged_pool_result_equals_single_thread_result`, `failed_worker_start_falls_back_to_single_thread`.
- [ ] **Step 2-4:** Implement; run; commit. Add a dev-only benchmark route `/bench` comparing engines.

### Task 22: GPU random search

**Files:** `crates/game-logic/src/optimizer/gpu/{mod,buffers,shader.wgsl}`; shader ported from `../andors-trail-wiki` branch `feature/optimizer-gpu-random-search` (`git show feature/optimizer-gpu-random-search:src/shaders/...`).
**Interfaces:** Produces `GpuEngine::try_new() -> Option<GpuEngine>` (None without WebGPU/adapter), `buffers::pack(&Dataset,&OptRequest)->PackedBuffers` (struct-of-arrays), engine selection `pick_engine()->Box<dyn Engine>` in order GPU, pool, single.

- [ ] **Step 1:** Tests: `pack_has_fixed_proc_slots_per_item`, `pick_engine_without_webgpu_returns_pool`, `pick_engine_without_workers_returns_single`; browser (WebGPU-enabled Chrome) test `gpu_top10_equals_single_thread_on_fixed_seed` within tolerance, skipped with a printed reason if no adapter.
- [ ] **Step 2-4:** Implement; run; commit. Record benchmark numbers (GPU vs pool vs single) in `docs/research/optimizer-benchmarks.md`. Stretch (only after parity ships): `wasm-bindgen-rayon` experiment, documented but not merged unless it beats the pool and a COOP/COEP solution is accepted.

---

## Phase E: SEO and ship

### Task 23: Prerendering and SEO

**Files:** `crates/data-build/src/{prerender,seo}.rs`, `crates/app/src/{router,seo_head}.rs`, `xtask` subcommand `prerender`.
**Interfaces:** Consumes `Dataset`. Produces `SiteConfig { site_url: String, version: String }` (from env `SITE_URL`), `prerender::all_routes(&Dataset)->Vec<Route>` (home, section lists, every detail page, calculator, wayfinder), `seo::meta_for(&Route,&Dataset,&SiteConfig)->Meta { title, description, canonical, og_image: Option<String>, robots: Robots, json_ld: String }`, `prerender::render_page(&Route,&Dataset,&SiteConfig)->PageFile { path:String, html:String }` (`<path>/index.html`; body is plain HTML with `h1`, key stats and related links as `<a href>` inside the app root), `seo::sitemap(&[Route],&SiteConfig)->Vec<SitemapFile>` (sharded when over 50,000 URLs), `seo::robots(&SiteConfig)->String`, plus a `404.html`. App side: `seo_head` updates `<title>`, description and canonical on client navigation; the router uses History API path routes and intercepts same-origin `<a>` clicks.

- [ ] **Step 1:** Native tests: `every_route_has_unique_title`, `descriptions_are_nonempty_and_at_most_160_chars`, `canonical_is_absolute_and_has_no_query`, `quest_description_contains_no_stage_text` (assert no stage `logText` substring appears), `calculator_with_build_param_is_noindex_and_canonicalizes_to_calculator`, `sitemap_lists_every_route_and_no_noindex_route`, `breadcrumb_json_ld_parses_and_has_correct_depth`, `name_suffix_is_dhayavar_handbook`, `unknown_path_has_404_html`, `credits_route_is_prerendered_and_in_sitemap`, `dist_contains_no_email_except_contact_email` (scan every generated file for email-like strings; only `t7vjbfsa@anonaddy.com` may appear), `json_ld_has_no_author_or_contact_point_other_than_contact_email`. Browser test: `footer_shows_contact_mailto_link`; `prerendered_text_matches_app_text_for_sample_routes` (load the prerendered file with JS disabled, record visible text of the main content; mount the app; compare).
- [ ] **Step 2-4:** Implement; run; wire into `cargo xtask site`; commit.
- [ ] **Step 5:** Run Lighthouse on five sample pages (home, an item, a monster, a quest, a map) against the built `dist/`; record SEO/performance/accessibility in `README.md`. Target SEO >= 95; fix anything below.

### Task 24: Netlify deploy, budget, verification

**Files:** `netlify.toml`, `crates/app/static/_headers`, `.github/workflows/deploy.yml`, `xtask/src/budget.rs`, `README.md`.
**Interfaces:** `_headers` sets `Content-Type: application/wasm` for `/*.wasm`, long immutable `Cache-Control` for hashed files (`/assets/*`, blobs, map images), `Cache-Control: no-cache` for HTML and the manifest, basic security headers; a commented-out COOP/COEP block for the opt-in threads experiment. Workflow: triggers on push to `main`, nightly cron (rebuild only when upstream `versionName` in `AndroidManifest.xml` differs from the deployed manifest `version`), manual dispatch; Rust cache, `cargo xtask site --fetch` with `SITE_URL` set, then `netlify deploy --prod --dir dist` with `NETLIFY_AUTH_TOKEN` and `NETLIFY_SITE_ID` secrets. `budget::check(&Manifest, wasm_gz_bytes)` fails the build above the budget.

- [ ] **Step 1:** Tests: `budget_fails_when_core_plus_wasm_exceeds_limit`, `budget_passes_under_limit`, `version_check_skips_when_unchanged`, `headers_file_sets_wasm_content_type`.
- [ ] **Step 2-4:** Implement; run; commit.
- [ ] **Step 5:** Deploy a preview (`netlify deploy` without `--prod`) and check by hand, recording results in `README.md`: `.wasm` served as `application/wasm` and compressed (`curl -I` with `Accept-Encoding: br, gzip`); the gzip blob type is not double-compressed into corruption (a known Netlify forum case; if it is, change the blob extension or serve it raw and let the edge compress); a deep link such as `/monsters/wolf` returns 200 with the prerendered HTML; `/nope` returns a real 404; optional: enable the COOP/COEP block on a preview and confirm `crossOriginIsolated === true` before attempting the threads experiment.
- [ ] **Step 6:** Manual checklist: first load size/time on a throttled connection, the sticky-header check on Items and Monsters, old hash-style links are not preserved (only `/categories` redirects to Items), Lighthouse numbers recorded.

---

## Self-review notes

- **Spec coverage:** shell and gate (T10), tables and drawer (T11-12), Home/Items/Monsters (T13), NPCs/Conditions/Quests (T14), Maps (T6, T9, T15), Categories retired with redirect (T13), Calculator, base64 import/export (T18-19), optimizer + pool + GPU (T20-22), Wayfinder (T16), pipeline and perf budget (T3-9, T24), name (T1, T10, T23), SEO and prerendering (T23), Netlify hosting (T24), new repo (T1).
- **Known deviations from the original spec text (spec updated):** blobs use zopfli gzip decoded in the browser (Netlify cannot serve precompressed `.br`); path routes replaced hash routes for SEO.
- **Open for execution:** exact Leptos/Trunk versions (pin in T1); `groups.toml` naming of the "Island caves" level tabs; confirm the `StageWithoutPrerequisite` count in T5 step 5 before building the Quests page.
