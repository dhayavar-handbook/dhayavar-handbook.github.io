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
| 16 | Wayfinder | in progress (W1-W11 code done; W9 sidebar and blocking and W10 overview and per-step map: 12 Wayfinder browser tests pass, native workspace tests pass; W11: nav, home tile, prerendered landing page, sitemap and service worker covered by tests, all native and browser tests pass; not yet done: the real-data site build and the by-hand checks of a Brightport to Blackwater route, the unconnected-exits example, blocking a step and the mine hop). The real `way` blob is 974,076 bytes gzipped (2.5 MB raw), over the plan's 600 KB limit; owner accepted it (2026-12-07), loaded on the Wayfinder page only |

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

## Next: tasks 16-24

Wayfinder (16), calculator and optimizer (17-22), and the rest of the deploy work (24, see above).

## Open decisions and risks

- **Map images are 640 MB** (585 MB full size, 55 MB previews) as lossless PNG. **Decision (owner, 2026-12-03): stay with lossless PNG for now and change only if GitHub Pages enforces a limit (1 GB site size).** Measured on 34 sample maps (extrapolated to all 1,324): lossless indexed PNG is impossible (3,900-117,000 colours per map); 256-colour lossy PNG is 21% (~125 MB) but loses small accents such as green sprouts; JPEG q80 (what the old site used) is 37% (~215 MB), q90 56% (~330 MB), q95 82%, with colours kept and slightly softer edges; lossless WebP is 1.9-2.8x larger than PNG. If a limit bites: JPEG q80 (flatten the few maps with semi-transparent pixels onto a background colour; bump `RENDER_VERSION`).
- **First visit is ~2.25 MB before any WASM**, against the ~1 MB budget. The icon atlas is 1.97 MB of it.
- **WASM size is unmeasured**: `trunk` cannot fetch `wasm-opt` on Windows ARM64 (see README setup).
- **311 quest stages have no inferable prerequisite** (113 set by ungated NPC conversations, 74 by map scripts, 44 never set by dialogue). The quest page shows who or what sets them.
- Map areas outside the world-map families show a readable id as their name; hand-written names are not provided.
- The world map is composed in the browser from per-map images (task 15), so `render_segment` was not needed; there is no pre-rendered world image.
- Licence for this repo and for the game's data and art is undecided; the repo is private. `SITE_URL` defaults to the Pages address; set the variable if a custom domain is used.

Deferred review findings (all tasks) are collected for the final whole-branch review.
