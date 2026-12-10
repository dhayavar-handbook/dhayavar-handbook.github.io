# Progress

Status of the Rust rewrite (plan: `docs/plans/2026-12-02-rust-frontend-rewrite.md`, spec: `docs/specs/2026-12-02-rust-frontend-rewrite-design.md`).

## Done: Phase A, the data pipeline (tasks 1-9)

| Task | What | Result |
| --- | --- | --- |
| 1 | Workspace scaffold, CI, tool pins | done |
| 2 | `dhayavar-model` types | done |
| 3 | Raw game-data loaders and fetch | done |
| 4 | Linking (drops, shops, conditions) | done |
| 6 | Maps, world-map segments, spawn join | 1,324 maps, 46 segments, 27 groups |
| 5 | Quest graphs, hostile NPC links, dialogue conditions | 210 quests, 4,745 stage links |
| 7 | Cost and exp formulas | match the old site on 1,013 items and 1,923 monsters |
| 8 | Blob writer, search index, icon atlas | core 279 KB gz, maps 137 KB, text 76 KB |
| 9 | Map renderer, `xtask` commands | all 1,324 maps in 18 s (old site: ~27 min) |

Tasks 6 ran before 5 on purpose: hostile-NPC detection needs spawn data.

## Phase B: app shell (tasks 10-12)

| Task | What | Result |
| --- | --- | --- |
| 10 | Look, shell, spoiler gate, search palette, credits page | done; 11 browser tests + native route tests |
| 11 | DataTable: virtualized, sortable, filterable, sticky header and first columns | done; 27 native + 10 browser tests |
| 12 | Detail pattern (drawer + full page, one URL) and atlas icons | done; 9 + 1 browser tests, native route and icon tests |

## Phase C: pages (tasks 13-16)

| Task | What | Result |
| --- | --- | --- |
| 13 | Home, Items, Monsters; effect sentences; `/categories` redirect | done; 8 native effect tests, 9 browser tests |
| 14 | NPCs, Conditions, Quests; lane layout for quest graphs | done; 6 native lane tests, 9 browser tests |
| 15 | Maps: pan/zoom viewport, world map with panel, search and cave markers, local map with monster icons (not spawn areas), signs, containers, exits and `?focus=` | done; 13 native tests, 13 browser tests; owner fixes: pan from a map image, monsters instead of spawn areas |
| 16 | Wayfinder | done and shipped (W1-W11, `a7f7102`): route search over the way graph, step sidebar with blocking, overview on the world map, per-step maps, nav and Home entries, prerendered landing page and sitemap entry; the way blob is 974,076 bytes gzipped (over the plan's 600 KB limit, accepted by the owner 2026-12-07) and loads on the Wayfinder page only. After shipping: Crossglen exits no longer sealed, route line visible on the world map, redundant map-change steps dropped, walking legs take the fewest diagonals, home meta mentions the Wayfinder. The by-hand route checks (Brightport to Blackwater, the unconnected-exits example, blocking a step, the mine hop) are not recorded as done |

Owner has started manual testing on the real data (world map panning and local map markers reviewed; fixes above). Still unchecked: overworld speed with 567 images, quest graphs with many lanes, the Potions tab (assumes category id `potion`). Manual-test recipe: `trunk build --dist <dir>` plus a static server that serves `dist/data` and `dist/maps` and falls back to `index.html`.

## Shipped early: GitHub Pages deploy (part of task 24)

The site is live at https://dhayavar-handbook.github.io/ (owner checked it, 2026-12-03). It was shipped ahead of tasks 16-23 on purpose, with the calculator and Wayfinder hidden from the nav and the Home tiles (their routes still parse; put the two `NAV` entries in `crates/game-logic/src/routes.rs` and the Home tile back when they ship).

- `.github/workflows/deploy.yml`: every push to `main` (and manual dispatch) runs `cargo xtask site --fetch`, copies `index.html` to `404.html` as the single-page-app fallback, and deploys `dist/` with the Pages actions (about 3 minutes). Repository setting: Pages source is GitHub Actions.
- Checked on the live site with `curl`: `.wasm` is `application/wasm` and gzip-compressed (376 KB transferred), the gzip data blob is served raw and its size matches the manifest (no double compression), map images load.
- Pages limits: every file is served with `Cache-Control: max-age=600` (no long-lived caching), no brotli, and unknown paths and deep links such as `/monsters/wolf` return the app shell with HTTP status 404. Prerendering (task 23, below) is the fix: every page is now a real file.
- This repository is the only working repository; it uses SHA-1 objects.

Still open from task 24: nightly rebuild when the upstream game version changes, `budget::check` and its tests, first-load size and time on a throttled connection, the sticky-header check, and recording Lighthouse numbers.

Map viewport: two-finger pinch zooms around the fingers and pans with their midpoint.

"Can turn hostile" now counts a spawn only when it is the same character (same name) as the NPC; other spawns are quest events.

Friendly monsters: a monster whose conversation can end without a fight (Unzel, Vacor, 89 in all) is listed with the NPCs, with its fight linked under "Can turn hostile"; its stats stay on the monster page (/monsters/<id>, reached from that link and the map).

Quest log revisions: stage cards take their border colour from the branch lane. Quests the game hides from its own log (`showInLog` 0, 73 of 213: development flags and behaviour hacks) are left out of the list, search, Home count and NPC/item links; their URLs still resolve. Effect sentences on item and monster pages link condition names to the condition page.

## Task 23: prerendering and SEO (built, not yet deployed)

`cargo xtask site` now ends with `cargo xtask prerender` (also runnable alone on a `dist/` that has the data and a fresh trunk build). It writes, from the data blob and the app's `index.html`:

- 4,641 pages as `<path>/index.html` (home, section lists, Credits, every item, monster, NPC, condition, logged quest and map), each with a unique `<title>` (`<name> · <section> · Dhayavar Handbook`, the id added when two entities share a name), a description of at most 160 characters, canonical URL, Open Graph and Twitter tags, JSON-LD (`WebSite` on Home; `BreadcrumbList` plus `WebPage` elsewhere) and a plain-HTML body (`<div id="prerender">`: heading, key facts, links, nav, footer with the contact address). Map pages carry their preview as `og:image`.
- `404.html` (`noindex`), `sitemap.xml` (`lastmod` is the build date), `robots.txt`. The deploy workflow no longer copies `index.html` to `404.html`.
- Site address: `SITE_URL` (default https://dhayavar-handbook.github.io). Canonical URLs end in a slash because Pages redirects `/items` to `/items/`.
- App side: `main.rs` removes `#prerender` before mounting; `SeoHead` updates title, description, canonical and `noindex` on in-app navigation with the same `meta_for` (`crates/game-logic/src/seo.rs`).
- Quest pages carry only name, starter and stage count (no log text, so no spoilers in snippets or source). Quests the game keeps out of its log, the Calculator and the Wayfinder get no page and are not in the sitemap; add them when they ship.
- Checked on the real data: 4,642 files, no duplicate titles, no description over 160 characters, no email except the contact address. Tests: 12 native in `crates/data-build/tests/prerender.rs`, 1 browser test for the head.
- Not done: Lighthouse run on the five sample pages, comparing the prerendered text with the app's text, a check on the live site after the first deploy (status 200 on `/monsters/<id>/`, real 404 on `/nope`), submitting the sitemap to search engines. Building the prerender on Windows took about 27 s (file creation); expect less on Linux.

## Phase D: calculator and optimizer (tasks 17-22)

| Task | What | Result |
| --- | --- | --- |
| 17 | Combat engine in `crates/game-logic/src/combat/` (ported from the old `optimizer-core`, no wasm glue), plus `adapter` (Dataset to engine records, `compute_summary`) | done; matches the old `computeCombatSummary` to 1e-9 on 150 cases (30 builds x 5 monsters incl. a crit-immune one, a third in horde mode) both from the old-shape records (`tests/combat.rs`) and from the real dataset (`data-build/tests/combat_adapter.rs`, needs `DHAYAVAR_GAME_DIR`); vectors from `docs/research/gen-combat-vectors.mjs` |
| 18 | Build codec (`game-logic/src/codec.rs`): the share link `?b=` (base64 of UTF-8 JSON, the old site's format, so old links open and new ones open on the old site) | done (uncommitted); 9 native tests in `tests/codec.rs`, 3 links made by the old encoder (`tests/vectors/old_links.json`, from `docs/research/gen-old-links.mjs`) |
| 19 | Calculator Build tab (`pages/calculator/`, state in `game-logic/src/calc_state.rs`, skill names and requirements in `skill_meta.rs`) | done and shown in the nav and on Home; 26 native tests (`tests/calc_state.rs`, 6 in `tests/skill_meta.rs`), 16 browser tests (`tests/calculator.rs`); the Optimizer tab is an empty placeholder; plan `docs/superpowers/plans/2026-12-10-calculator-build-tab.md`, design `docs/superpowers/specs/2026-12-10-calculator-build-tab-design.md` |
| 20-22 | Optimizer (worker, pool, GPU) | not started |

Task 17 notes: the old engine's `search.rs` (the optimizer) is not ported yet (task 20); its config types are already in `combat/model.rs`. Found by checking the game's Java source while testing the adapter, and fixed in the data (blob format 3):
- A condition entry without a magnitude means 1 for gear (`addedConditions`, which are also forever) and -99 elsewhere (`ItemTraitsParser`); -99 with a duration, or on gear, is immunity. `data-build` had used -99 for all, which made valugha_gloves, miner_tunic and miner_hood read as immunities; they now apply at strength 1, as the old engine did.
- `increaseAttackerCurrentAP` (item on-hit-received effect) is now kept in the dataset (`Effect::attacker_ap_*`); no current game file uses it.
- Immunity to critical hits is the game's rule by monster class (ghost, construct, demon), derived in the adapter. The old site never set the flag, so for 189 monsters the engine now differs from the old site when the player has critical chance.
- Expected values the old JavaScript could not compute (NaN with miner_hood or miner_tunic equipped, from a missing magnitude) are only required to come out finite.

Task 18 notes: `encode_build(&Payload)` has no version argument (the plan's `v:u8`): the format has one version, the old site's, and has no version field. `decode_build(input, &Dataset)` takes a bare code, `?b=<code>` or a whole URL (percent-encoded or not, URL-safe alphabet and missing padding tolerated) and returns the payload plus `dropped` (items, monsters, conditions and skills the data no longer has, each with where it was used); errors are `Empty`, `NotBase64`, `NotJson`. Wrong-typed fields fall back to defaults as in the old decoder. The old decoder's level-dependent resets are in `game-logic/src/build_rules.rs` (`reconcile`, below), not in the codec: call it after decoding and whenever the level changes. `encode_query` percent-encodes `+ / =` (the old encoder left them bare, and a `+` in a query reads as a space). `decode_build` against the real dataset is tested in `data-build/tests/build_real_data.rs` (ignored, needs `DHAYAVAR_GAME_DIR`); the other tests use `decode_with` and a plain id set. Skills the game has but the calculator does not model (barter, coinfinder, magicfinder, sporeImmunity, shadowBless, ...) are reported as dropped skills.

Build rules (task 18, `game-logic/src/build_rules.rs`): `reconcile(&mut BuildSpec, &skill_grants) -> Vec<Reset>` is the old site's three reset steps (too many level-up points clears them all; too many skill points clears the skills; fortitude points the level is too low for are removed and the rest clamped, and the fortitude skill level follows), plus `skill_point_budget`, `skill_points_spent`, `claimed_levels`, `free_levels` and `level_up_choices_complete` (the engine panics unless the choices add up to level-1, and `reconcile` clears only choices that are too many, so the Build tab must check this before computing). It matches the old JS on 400 random builds (`tests/vectors/reconcile.json`, from `docs/research/gen-reconcile-vectors.mjs`).

Quest-granted skill levels: newer game versions let conversations raise skills (`skillIncrease` rewards), and those levels cost no skill point. The data only says what is possible, so a build never gets free levels by assumption: `data-build` lists each reward as a `SkillGrant { id, skill, givers }` in `Dataset::skill_grants` (blob format 4; 33 in the current game, 21 skills; id is the phrase id, or `phrase:skill` when a phrase raises two skills; the giver is the NPC whose conversation reaches it, empty for one reward, an unknown book in Mt. Galmore), and the build carries `BuildSpec::quest_skills`, the ids its owner says they went through (wire field `questSkills`, absent in old-site links). Only a claim that names a grant in the data frees a level, and only for that grant's skill; a claim also lifts the skill to at least that level; a skills reset keeps the claimed levels. The one assumption left is the game's own rule that a weapon or armor proficiency can only start from a quest (`firstLevelRequiresQuest`), so its first level is free without a claim, as on the old site. The Build tab (task 19) must show the interactions per skill (skill, NPC) as explicit choices when a skill is raised, and a claimed quest level still needs the skill's own level requirement (a fortitude point needs level 5, 20, ...). The calculator's skill list is the old site's 32 skills; rewards for others (barter, coinfinder, magicfinder, sporeImmunity, shadowBless) are in the data but a link naming those skills reports them as dropped.

## Next: tasks 20-24

The optimizer (20-22) and the rest of the deploy work (24, see above). The Wayfinder (16) and the Calculator's Build tab (19) are built.

Task 19 notes: points may stay unspent, never exceed what the level gives: level-up choices at most level-1 (the engine now only panics above that; `apply_level_up_choices` in `combat/level_model.rs`), skill points at most `skill_point_budget` (`reconcile`). Quest-granted levels are one checkbox per grant under each skill, labelled by the giver NPC; ticking one frees a level and lifts the skill, unticking takes the level back only when no skill point can pay for it (`CalcState::set_grant`). The page keeps its state in `?b=` with replace-state (`Router::replace`). "Turns to kill" is the engine's own whole-turn count (`hp_loss_per_kill / hp_loss_per_turn`). The skill list is 33 skills (`skill_ids::ALL`), not 32. Not done: a by-hand check of the page on the real data, equipment-granted conditions are not listed as locked rows, no Lighthouse run, and the Calculator is in the sitemap and prerender only as a small landing page.

## Open decisions and risks

- **Map images are 640 MB** (585 MB full size, 55 MB previews) as lossless PNG. **Decision (owner, 2026-12-03): stay with lossless PNG for now and change only if GitHub Pages enforces a limit (1 GB site size).** Measured on 34 sample maps (extrapolated to all 1,324): lossless indexed PNG is impossible (3,900-117,000 colours per map); 256-colour lossy PNG is 21% (~125 MB) but loses small accents such as green sprouts; JPEG q80 (what the old site used) is 37% (~215 MB), q90 56% (~330 MB), q95 82%, with colours kept and slightly softer edges; lossless WebP is 1.9-2.8x larger than PNG. If a limit bites: JPEG q80 (flatten the few maps with semi-transparent pixels onto a background colour; bump `RENDER_VERSION`).
- **First visit is ~2.25 MB before any WASM**, against the ~1 MB budget. The icon atlas is 1.97 MB of it.
- **WASM size is unmeasured**: `trunk` cannot fetch `wasm-opt` on Windows ARM64 (see README setup).
- **311 quest stages have no inferable prerequisite** (113 set by ungated NPC conversations, 74 by map scripts, 44 never set by dialogue). The quest page shows who or what sets them.
- Map areas outside the world-map families show a readable id as their name; hand-written names are not provided.
- The world map is composed in the browser from per-map images (task 15), so `render_segment` was not needed; there is no pre-rendered world image.
- Licence for this repo and for the game's data and art is undecided; the repo is private. `SITE_URL` defaults to the Pages address; set the variable if a custom domain is used.

Deferred review findings (all tasks) are collected for the final whole-branch review.
