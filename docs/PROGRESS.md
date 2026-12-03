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
| 16 | Wayfinder | not started |

Owner has started manual testing on the real data (world map panning and local map markers reviewed; fixes above). Still unchecked: overworld speed with 567 images, quest graphs with many lanes, the Potions tab (assumes category id `potion`). Manual-test recipe: `trunk build --dist <dir>` plus a static server that serves `dist/data` and `dist/maps` and falls back to `index.html`.

## Next: tasks 16-24

Wayfinder (16), calculator and optimizer (17-22), SEO and ship (23-24).

## Open decisions and risks

- **Map images are 640 MB** (585 MB full size, 55 MB previews) as lossless PNG. **Decision (owner, 2026-12-03): stay with lossless PNG for now and change only if Netlify enforces a limit.** Measured on 34 sample maps (extrapolated to all 1,324): lossless indexed PNG is impossible (3,900-117,000 colours per map); 256-colour lossy PNG is 21% (~125 MB) but loses small accents such as green sprouts; JPEG q80 (what the old site used) is 37% (~215 MB), q90 56% (~330 MB), q95 82%, with colours kept and slightly softer edges; lossless WebP is 1.9-2.8x larger than PNG. If a limit bites: JPEG q80 (flatten the few maps with semi-transparent pixels onto a background colour; bump `RENDER_VERSION`).
- **First visit is ~2.25 MB before any WASM**, against the ~1 MB budget. The icon atlas is 1.97 MB of it.
- **WASM size is unmeasured**: `trunk` cannot fetch `wasm-opt` on Windows ARM64 (see README setup).
- **311 quest stages have no inferable prerequisite** (113 set by ungated NPC conversations, 74 by map scripts, 44 never set by dialogue). The quest page shows who or what sets them.
- Map areas outside the world-map families show a readable id as their name; hand-written names are not provided.
- The world map is composed in the browser from per-map images (task 15), so `render_segment` was not needed; there is no pre-rendered world image.
- Licence for this repo and for the game's data and art is undecided; the repo is private. `SITE_URL` is unknown (needed for canonical URLs and the sitemap).

Deferred review findings (all tasks) are collected for the final whole-branch review.
