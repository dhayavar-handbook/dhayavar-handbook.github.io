# Dhayavar Handbook: full Rust frontend rewrite of the Andor's Trail wiki (design)

Date: 2026-12-02. Status: draft for approval. Personal project.

## Intent and why

Rewrite the React 17 / Create React App wiki as a Rust/WASM single-page app with no JS application code. Priorities, in the owner's order:

1. **Look.** The current site is unstyled browser defaults. The chosen direction is "Pixel-Brutalist": cream paper (#f4efe3-ish), hard 2-3px black borders, offset hard shadows, monospace type, a yellow highlight accent, chunky pixel-art icons rendered crisp (`image-rendering: pixelated`).
2. **Build time.** Map rendering currently takes ~27 min (node-canvas). Target: seconds to low minutes, in parallel Rust.
3. **Load time / performance.** Today the browser fetches raw game XML/JSON, parses it and cross-links everything (`Main.linkTemp()`) on each visit.
4. **Experimentation.** The owner wants to explore Rust frontend tooling; this is part of the point, not a side effect.

## Goals

- Feature parity with the current site, except the faction checker (dropped):
  items, item categories, monsters, NPCs, quests, conditions, maps (global + local), cost and exp calculators, the build calculator/optimizer, wayfinder, savegame parsing used by those tools.
- **One dataset only**: the site always tracks the latest game master. No stable/dev split, no `/dev` route, no dataset switcher (decided by owner).
- Static hosting on **Netlify** (owner's likely host; output stays host-agnostic static files, so GitHub Pages remains possible). Deep links must work after refresh. See "Hosting" and "SEO" sections.
- Numerical behaviour of the cost/exp formulas and the optimizer stays identical to the game logic and to the existing `optimizer-core`.

## Non-goals / anti-goals

- No backend, no SSR requirement.
- Not a pixel-for-pixel port of the old layout; the look is redesigned.
- Anti-goal: a shiny site that loads slower than the old one. A multi-MB WASM blob on first paint counts as failure.
- Faction checker, `FactionCalculator`, `FactionGatedContent` are not ported (but see Open point on gating).

## Constraints

- Windows dev machine; Rust toolchain and `wasm-pack` present; `trunk` is not installed yet.
- Game data is not checked out locally right now. The pipeline must read the game repo (`AndorsTrailRelease/andors-trail`, `AndorsTrail/app/src/main/res/{values,xml,drawable,raw}`), either a local checkout path or a fetch at build time, as CI does today.
- Version stamping (currently `bin/getVersion.js` writing `.env`) moves into the pipeline.

## Approaches considered

**Frontend framework**
- **Leptos (chosen).** Fine-grained signals, no virtual DOM, smallest and fastest updates, router included, close to React's mental model for porting. Plain CSS suits the brutalist style.
- Dioxus: nice DX, heavier runtime, strengths (desktop/mobile) unused here.
- Yew: mature, but virtual DOM, larger and slower.

**Data and asset pipeline**
- **Pre-linked build-time data (chosen).** A Rust build tool parses the game files once, performs all cross-linking, and emits compact binary blobs. The browser only deserializes.
- Rejected: port the runtime fetch/parse/link logic as-is into WASM. That keeps the main load cost and merely changes the language.

The owner delegated the how-it-gets-made choices; the picks above are the author's calls.

## Design

### Workspace layout

```
Cargo.toml              (workspace)
crates/
  model/        shared types (Item, Monster, Npc, Quest, Condition, Map, ...),
                already-linked: ids resolved to indices, backlinks precomputed
  data-build/   library: parse XML/JSON/TMX -> linked model; used by xtask
  game-logic/   cost + exp formulas, savegame parser, wayfinder graph,
                optimizer (existing optimizer-core moved in, no JS glue)
  app/          Leptos CSR app (Trunk entry)
xtask/          `cargo xtask data|maps|site|serve `
style/          single hand-written CSS file (design tokens as CSS variables)
```

`model` and `game-logic` are plain Rust, native-testable, shared by build tool and app.

### Data pipeline (replaces `Main.linkTemp`)

- `xtask data`: reads `loadresources.xml`, parses items, monsters, categories, conditions, droplists, conversations, quests, worldmap, and every `.tmx` map (base64+zlib layers). Performs the join: item to category/droplists/conversations, monster to droplist/spawn groups/conversation, conversation walk for quest rewards/requirements with back-links, map object groups linked to monsters/conversations/droplists.
- Emits one core blob (entities + links, `postcard`, precompressed as gzip with zopfli and decoded in the browser by `DecompressionStream`) and lazily loaded blobs for heavy/rare data (map tile data, conversation text if large). Data warnings that the old code printed under `DEBUG` become build-time diagnostics in the xtask output.
- Search index prebuilt at build time (names tokenized), so first search needs no indexing pass.

### Maps

- `xtask maps` renders every `.tmx` in parallel (`rayon` + `image`) from the tilesheets to WebP, only re-rendering when map or tilesheet content hash changed (cache keyed by hash). Local map page shows the pre-rendered image plus an overlay of objects (spawns, signs, scripts, containers) drawn as DOM/SVG from linked data.
- Global map uses the same renderer output plus segment data from `worldmap.xml`.
- Replaces `bin/generateMapImages.js`, `bin/mapParser.js`, `bin/xmlParser.js` and removes the duplicated parser (`src/utils/MapParser.jsx`).

### App

- Leptos CSR, router with routes per domain (items, monsters, npc, quests, conditions, maps, calculators, wayfinder); route-level code stays in one WASM module initially. Heavy tools (optimizer, wayfinder) are split into a separately loaded WASM chunk only if size measurement shows the main bundle exceeds budget.
- Tables: own virtualized, sortable, filterable table component (replaces vendored `react-grid-table`); filter chips per category, global search / command palette (Ctrl/Cmd+K).
- Detail pages render link tables from the precomputed back-links.
- Optimizer acceleration (threads and GPU) is in scope as an experiment track; see "Optimizer: threads and GPU" below.

### Optimizer: threads and GPU (experiment track)

Builds on `../andors-trail-wiki/2026-08-06-optimizer-native-acceleration.md` and the old repo's `feature/optimizer-gpu-random-search` branch (WGSL shaders already written there; reuse them, port the JS glue to Rust).

- **Constraint:** the default threading path must not depend on cross-origin isolation. Netlify can send COOP/COEP via a `_headers` file (so shared-memory threads become possible), but `COEP: require-corp` blocks any cross-origin subresource and the docs and forum reports show setup pitfalls, so the worker pool stays the default and the isolated-threads path is an opt-in experiment, verified with a real Netlify test deploy.
- **Threads (default path):** a pool of N Web Workers, each running its own single-threaded WASM instance and searching a shard of the best-first space; results merged on the main thread by message passing. Pool code is written in Rust (`wasm-bindgen`, `web-sys`), with no hand-written JS glue files.
- **Threads (stretch experiment):** `wasm-bindgen-rayon` shared-memory threads, only if COOP/COEP headers are enabled on the host (feasible on Netlify via `_headers`; keep them scoped so the rest of the site is unaffected). Benchmarked against the pool before adopting; not required for parity.
- **GPU:** random search as WebGPU compute, one random combo per GPU thread, CPU reduces to the top 10. Implemented in Rust via `wgpu` (WebGPU backend) running the WGSL shader on struct-of-arrays buffers.
- **Fallback chain:** GPU, then worker pool, then single-thread WASM, chosen by feature detection, with no loss of functionality. A dev-only benchmark page compares engines and checks result equivalence against single-thread WASM on fixed seeds.
- **Sequencing:** single-thread WASM optimizer ships first (parity), the pool next, GPU last, so the rewrite is never blocked by the experiment.

### Look

Design tokens in CSS variables: paper, ink, accent yellow, per-category accent colors, border width, shadow offset. Mono font stack with a self-hosted subsetted font only if it measurably helps; otherwise system monospace (zero font load). Icons from the game's sprite sheets, cut at build time into one atlas so icon cells are CSS background positions, not hundreds of requests. Light theme first; dark variant is a later add since all colors are tokens.

### Performance budget (to verify, not assume)

- Main WASM + data core, compressed: target under ~1 MB total on first visit (measure; adjust splitting if exceeded).
- Release profile `opt-level=z`, LTO, `wasm-opt -Oz`, `panic=abort`.
- Long-term caching: content-hashed filenames.
- Initial table render virtualized; no full-DOM render of thousands of rows.

### Build and deploy

- `cargo xtask site` produces `dist/` (app bundle, data blobs, map images, prerendered HTML, sitemap), then deploys to Netlify. Build runs in GitHub Actions (Rust and Trunk are not in Netlify's build image, and the nightly "rebuild when the upstream game version changes" job needs Actions anyway) and publishes the finished `dist/` with the Netlify CLI and an auth token; Netlify only serves. This is the author's call; the alternative is Netlify's own build. The manual stable-ref pin does not exist.
- Old React code is removed at the end, not kept in parallel.

## Decisions for the builder (calls made by the author, easy to change)

- **New repo (owner decision):** the rewrite starts in an entirely new repository, in this folder (`dhayavar-handbook`), with no shared history with the old React repo. The old repo (`../andors-trail-wiki`) stays untouched and is the reference for behaviour, plus two assets to reuse: its optimizer crate `rust/optimizer-core` (copy into `crates/game-logic`) and the WGSL shaders on its `feature/optimizer-gpu-random-search` branch. Old site goes offline (or is redirected) when the new site reaches parity. The repo is not yet `git init`-ed.
- Routing: **path routes with the History API** (`/items/wolf`), not hash routes, because search engines do not index URL fragments (see "SEO"). Unknown paths get a real `404.html`.
- `postcard` + zopfli gzip for blobs (Netlify does not allow overriding `Content-Encoding`, so precompressed `.br` cannot be served as such; browsers decode gzip natively via `DecompressionStream`, so no decoder is added to the WASM. Netlify also compresses text responses at the edge; whether it compresses `.wasm` and the blob type must be measured on a test deploy and an explicit `Content-Type: application/wasm` header set in `_headers`); `rayon` + `image` for maps; WebP output.
- Work order: model + data-build + data tests against real game data, then app shell + look + items table, then remaining domains, maps, calculators/optimizer, wayfinder, deploy.

## Left to the builder

- Exact crate versions, Leptos version and whether to use `cargo-leptos` vs Trunk.
- Blob splitting boundaries, table virtualization implementation, atlas packing.

## Open point

Some existing content pages were gated by `FactionGatedContent`. With faction checking dropped, the default is to show that content ungated; confirm during implementation if any page depends on it.

## Verification

- Data pipeline: golden tests comparing linked counts and sampled backlinks against the old app's behaviour on the same game ref; zero unresolved-link warnings regressions.
- Cost/exp formulas and optimizer: reuse existing test vectors/`optimizer-core` tests.
- Visual/perf: Lighthouse-style measurements of first load and bundle sizes against the budget above.

## Page presentation decisions (agreed with owner, page by page)

Shared shell:
- Pixel-Brutalist nav bar, flat links; global search (Ctrl/Cmd+K) available on every page. No dataset switcher.
- Footer: game version, links to the game's Play Store page and forum.
- **First-visit spoiler gate:** on a visitor's first visit, a full-screen modal covers the site with a spoiler warning and must be acknowledged (remembered in localStorage). No per-section spoiler tag on Quests.

1. **Home:** hub of section tiles with counts (Items, Monsters, NPCs, Quests, Maps, Build calc), with a prominent search bar (live results across entity types) above the tiles. Nav is flat (Items, Monsters, NPCs, Conditions, Quests, Maps, Calculator, Wayfinder; 8 entries fit without a dropdown): author's call.
2. **Items:** category tabs (Weapon, Armor, Shield, Head, Potion, …; Potions is a tab with its own columns, not a separate table), a text filter, and a stat table with switchable column groups (Combat, Resist/Max stats, Economy, All). **The table header is sticky while scrolling** (owner's biggest pain point in the old site; applies to every table in the app). Name column sticks horizontally too. Row click opens the item: side drawer beside the list with a shareable URL, plus an "open full page" link (author's call, owner hasn't confirmed).
3. **Monsters:** same table behaviour as Items (sticky header, column groups, filter), no category tabs; filters for monster type/faction and "found in map". Row click opens a side drawer (URL `/monsters/<id>`); "open full page" shows the same content full-width at the same URL; both drawer and full page ship (author's call, owner didn't object). Detail sections: **Effects** (conditions and special effects, written as plain sentences grouped by trigger: "When it hits you", "When you hit it"; each line states chance, who receives it (you / itself), the condition, magnitude and duration; no "when it kills you" group for monsters), **Drops** (item, drop chance as a number, no bars; gold range), **Found in** (maps, linking to the map page). No dialogue section.
4. **NPCs:** list columns: icon, name, locations, Shop (item count), Quests (count); quick filters "has shop", "has quests", plus a "can turn hostile" filter. Drawer / full page same pattern as Monsters. Detail sections: **Locations** (map links), **Shop** with column headers (Item, Price = what you pay, Sell = what you get, from the game's cost formulas; the old "Buy" column was the -15% price), **Quests** involved, **Gives (via quests)** listing each item together with the specific quest that gives it. **Can turn hostile** section, derived at build time (see below).

   *Hostile-NPC linking (verified against the live game data, 2026-12-02):* NPCs and monsters are the same record type; the old wiki just splits them on whether the record has `maxHP`/`attackChance`. There is no explicit "becomes hostile" field. Two derivable cases, found by walking the NPC's conversation graph at build time:
   - reply with `nextPhraseID: "F"` (fight): the NPC itself fights, using its own stats. 143 of 180 stat-bearing records with dialogue have such a branch; only 4 stat-less NPCs do (e.g. `leta`).
   - `spawnAll` reward: the conversation spawns a spawn group, usually hostile guards or "_evil"/"_fight" variants (e.g. `brightport_gunfrykstill` triggers an arrest that spawns guards). ~420 such rewards are reachable from stat-less NPC dialogues. Linked NPC -> spawn group -> monsters, using the existing spawn-group join.

   *Revision (owner, after the above):* no spawn data on NPC pages. The drawer only shows a **"Can turn hostile"** badge when the build-time conversation walk finds a fight branch ("F" reply, or a spawn trigger), with a link to the monster page(s) concerned. No spawn groups, locations or maps are displayed for this. (Author's reading: a spawn-trigger NPC links to the monster entries it brings in, without showing where they spawn.)
5. **Quests:** list columns: icon, name, stage count, total XP, "starts with" (NPC); text filter; list shows names only (no story text). Quest page is full-page only (no drawer): a **git-graph style vertical lane view** (like the IntelliJ git log): each stage is a square node on a lane with a card (stage text, who sets it, what's needed to continue, XP); forks and merges are curved connectors; lane colors distinguish parallel paths (black main, accent alternatives); long runs collapse to "N more stages". **No stage numbers are displayed; no "path unknown" marking.** **A quest can have multiple endings**: each stage with `finishesQuest` is an END node at the tip of its lane, with its own XP and reward. Graph is reconstructed at build time from prerequisite/reward links (conversations, plus map scripts, kill and item requirements); the owner states every stage has a clear prerequisite, so the build emits a **warning for any stage with no recovered prerequisite** (not shown to visitors). The early prototype using only dialogue requirements recovered about 6 links for a 14-stage quest, so non-dialogue sources are required. No extra spoiler hiding beyond the first-visit gate.
6. **Conditions:** filterable list (buff / debuff / stacks badges and filters, category) where the ~16 stat columns collapse into one plain-language **Effect** sentence per condition, with an optional column switch to show raw stat columns for sorting. Same drawer + full-page pattern. Detail: effect, stacking behaviour, **Applied by** grouped by source (monsters, items, dialogue/quests; each with trigger, chance, duration) and **Cured by** (entries that clear it).
7. **Maps:**
   - **Global map** (`/maps`): pannable/zoomable overworld (segment `world1`, 567 maps) with a find-a-map search, clickable segments (hover: name + summary), and a **"Separate maps" panel** beside it. It is the same world; the game's world-map file just draws these 45 segments (drawn at overlapping coordinates) as separate clusters, which the old site never made reachable. The panel has an Overworld entry on top; multi-level families expand to level tabs, and single areas are a flat alphabetical list. Cave-entrance markers on the overworld jump to the matching entry. Grouping uses segment ids plus a small hand-written override table (names and families):
     - Families with levels: **Undertell** (floor1, floor2, level3, level4, level5, level7), **Ratdom** (ratdom_cave, level_4, 5, 6), **Elm Mine** (elmmine, elmmine2f, elm4f, elm5f), **Lost Mine** (lostmine1-4), **Blackwater** (bwentry, bwentry2, bwsettlement, bwcave1, bwcave2), **Island caves** (island_caves, island_cave_2).
     - Single areas, flat list: bpcave, laeroth_caves, laeroth_prison, basiliskcave, arulircave, crackshot_hideout, lakecave, waterwayacave, gargoylecave, lodar5cave, lodarcave, mountaincave, pwcave, snakecave, waytobrimhavencave, omi2_bwmhole, haunted_underground, flagstone, gamjee_well, fungi_panic.
     - Elm Mine and Lost Mine are separate families (owner request).
   - **Local map** (`/maps/<id>`): just the pre-rendered map with markers (monster spawn zones, NPCs, containers, signs, exits), no side panel and no layer toggles. Markers use the real spawn zones (not randomly scattered icons); hover shows the name, click opens the monster/NPC page or the neighboring map. Links from other pages ("Found in...") open the map centered and highlighted on that marker.
   - About 386 of 1,324 maps are in no segment (likely interiors); they are reachable via search and exit links. Not given a place in the panel unless the owner says otherwise.
8. **Categories:** retired as a page and nav entry (owner decision). Each category tab on the Items page shows a one-line header with the category's details (inventory slot, size, action type). A bare `/categories` route redirects to Items so old links survive. (`CostCalculator`/`ExpCalculator` are not pages: they are formulas that feed the Items price and Monsters XP columns.)
9. **Calculator:** one page, two tabs.
   - **Build tab:** compact cards for Level (with stat points), Equipment (slot grid with item icons, not dropdowns), Skills (incl. fortitude), Active conditions; opponent picker and a **Results card pinned beside the build** (damage/turn, turns to kill, HP change per kill, collapsible formulas, player stats); horde mode option.
   - **Optimizer tab:** settings (targets, max item level, candidates per slot, max HP loss/kill, locked slots, excluded items, 1-copy limits, start-from build, random search), Run/Cancel with progress and throughput, an **engine badge** (GPU / worker pool / single thread, per the fallback chain), and a Top-builds table where **Apply** loads a result into the Build tab.
   - **State sharing:** whole state stays in the URL query, plus a **Copy link** button, plus **Export / Import as base64 text** so builds survive a change of site URL: Export shows the base64 string with a copy button; Import takes pasted text (accepts the bare base64 string or a full link containing `?b=`), validates it and loads it. The format is the same as the current site's: base64 of UTF-8 JSON `{build, opponentId, optimizerConfig, hordeConfig}`, so old shared links import unchanged; new exports add an optional version field `v`. Since the data tracks the latest game, ids that no longer exist (removed items/monsters/conditions) are dropped on import with a visible notice listing them rather than failing.
10. **Wayfinder (Ratdom):** deliberately **no visualization for now** (owner will expand it later). Ported as a functional equivalent of the old page in the new style: start and end pickers (searchable selects plus the points-of-interest quick buttons), door 533 / door 545 switches, a Find path button, and the result as a readable step list (each step "<direction> → <map>", with links to the map pages; "fall down" steps for one-way drops; "No path found" state). The route-finding lives in `game-logic` as a generic graph + BFS over named nodes and directions, separate from the Ratdom data, so other mazes and a map view can be added later without redoing it. The hand-written edge list is ported verbatim (including the old data's known quirk on the `ratdom_maze_657` -> `ratdom_maze_666_up` edge, which has an undefined direction and is labelled "unknown"); deriving the graph from map exits at build time was suggested but is **deferred**.

## Summary of presentation decisions

Pages: Home, Items, Monsters, NPCs, Quests, Conditions, Maps (global + local), Calculator (build + optimizer), Wayfinder. Faction check and Categories are removed as pages. Common patterns: sticky table headers everywhere, list + side drawer + full-page detail (Items, Monsters, NPCs, Conditions), full-page-only for Quests and Maps, global search (Ctrl/Cmd+K), first-visit full-screen spoiler gate, a single always-latest dataset.

## Name

The project and the site are called **Dhayavar Handbook** (repo and workspace name `dhayavar-handbook`). The nav brand, page titles (`<page> · <section> · Dhayavar Handbook`), footer, manifest and social cards use it. The footer states that it is an unofficial fan site for the game Andor's Trail, with links to the game. The mockups still show the placeholder brand "AT/WIKI".

## Hosting: Netlify (verified 2026-12-02 against Netlify docs; items marked "to test" need a real deploy)

- Static site: yes. Custom response headers via `_headers` or `netlify.toml [[headers]]` on path patterns; works for files Netlify serves from its own store (documented). Pattern: `*` wildcards, `:placeholders`; `Content-Encoding` and a few others cannot be overridden.
- Rewrites: a `200` redirect is a rewrite; real files win unless forced with `!`. With prerendered files for every valid page, no catch-all is needed (unknown paths then fall to `404.html` with a real 404 status). The client-side router still handles in-app navigation.
- Compression: Netlify announced automatic Brotli and gzip at its edge (2020 post; not re-verified for `.wasm` and custom blob extensions: **to test**).
- `.wasm` MIME type: not documented on Netlify; set `Content-Type: application/wasm` explicitly in `_headers` (needed for streaming compilation). **To test.**
- COOP/COEP: ordinary headers, so settable; community reports of problems (placement of `_headers` in the publish dir, or `netlify.toml`). **To test** before relying on it.
- Canonical host: configured through `SITE_URL` (env var read by `xtask`); not known yet, needed for canonical links, sitemap and social tags.

## SEO

Search engines do not index URL fragments, so the original hash-route plan would make every page the same URL. Required changes and additions:

- **Path routes** (above) and real `<a href>` links everywhere, so crawlers can follow the site; the client router intercepts clicks.
- **Prerendered HTML for every page**, generated by `xtask` (not by hydrating): Home, section lists, every item/monster/NPC/quest/condition/map detail page, Calculator and Wayfinder landing pages. Each file has a unique `<title>` and meta description, `<link rel="canonical">`, Open Graph and Twitter tags, a heading structure (`h1` = entity name), and a plain-HTML body (name, key stats, related links as anchors) inside the app root; the WASM app replaces it on load. The prerendered body must be consistent with what the app renders (a test compares the visible text of both). Roughly 5,000 files (about 1,200 items, 600 monsters, NPCs, 1,324 maps, quests, conditions).
- **Structured data:** JSON-LD `BreadcrumbList` on every detail page and `WebSite` (with name) on Home; entity pages use `WebPage` with `about`; no invented `Product`/`Review` types.
- **`sitemap.xml`** (sharded into an index if over 50,000 URLs or 50 MB), **`robots.txt`** pointing to it, `lastmod` from the game version date.
- **Quest pages:** meta descriptions are neutral (no story text) so spoilers do not appear in search snippets. Page text is still in the HTML.
- **Spoiler gate vs crawlers:** the gate is a JS-added overlay over content that is already in the DOM (never `display:none` content, no cloaking); it is dismissible and accessible (focus trap, `role=dialog`).
- **Canonical rules:** drawer/full-page share one canonical URL; `?focus=` and calculator `?b=` variants canonicalize to the base page; calculator build pages with `?b=` are `noindex`.
- **Performance as SEO:** the bundle budget and prerendered content give a fast first paint; report Lighthouse (performance, SEO, accessibility) in the deploy checklist; target SEO >= 95 on sampled pages.
- **Images:** map images and icons have `alt` text; map pages offer an Open Graph image.
- **Not in scope:** server-side rendering/hydration frameworks; paid or analytics tooling.

## Contact

The only contact route anywhere on the site is the email address `t7vjbfsa@anonaddy.com` (owner decision). No other email addresses, phone numbers, personal names, social handles, forms or "about the author" details appear in the pages, prerendered HTML, `<meta>` tags, JSON-LD (no `author`, `publisher` person or `contactPoint` other than this address), web manifest, sitemap or repository README. The address lives in one config constant (`CONTACT_EMAIL`) and is shown in the footer as a `mailto:` link, with a short line on what to write about (corrections to the data, bugs). The footer's links to the game's Play Store page and forum remain; they are links to the game's own pages, not contact details for this site. The old site's "Contact and links" section is not carried over. A build-time check fails if any other email-like string appears in `dist/`.

## Credits and fan-site notice

- **Notice:** every page footer says this is an unofficial fan site for Andor's Trail, not affiliated with or endorsed by the game's team, and links to `/credits`.
- **Credits page (`/credits`, indexable, in the sitemap, not in the nav):** (1) what the site is and the unofficial-fan-site statement; (2) the game: name, creator and development team as credited by the game itself ("Created and originally programmed by Oskar Wiksten", "Copyright 2013-2026 The Andor's Trail development team"), with links to the game's Play Store page, forum and source repository; (3) data and text: the game's content is copyright its respective authors, with a link to the game repository's `contributors.md`; (4) graphics: a statement that the graphics come from many contributors, with a link to the game repository's `gfxcontrib.md`; (5) the site's contact address (the single `CONTACT_EMAIL`, nothing else); (6) the game version the data was built from. Wording stays factual: it states origin and attribution and makes no claim about licences or permissions.
- **Repository:** private (owner decision). Nothing is published from it until the owner decides. No permission or licence-gating section is part of this design.
