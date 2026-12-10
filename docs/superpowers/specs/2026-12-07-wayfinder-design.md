# Wayfinder: shortest path between any two tiles in the world

Status: design, awaiting approval. Replaces task 16 of `docs/plans/2026-12-02-rust-frontend-rewrite.md` (the Ratdom-only Wayfinder) and the "deferred" note on deriving the graph from map exits in the design spec.

## Intent

A player picks a start tile on a start map and an end tile on an end map. The Wayfinder draws the shortest route on the world map as an overview and lists it step by step in a sidebar. Clicking a step opens that map with that leg of the route drawn on it. The player can say "this step doesn't work for me" and get a new route.

## Goals

- Route between any two walkable tiles of any two of the 1,324 maps.
- Tile-accurate: the route is a true shortest walk (fewest tiles) inside each map.
- Derived from the game data at build time. No hand-written edge list, including the Ratdom doors (the old door 533/545 switches go away).
- Assume the player has solved everything. Let the player block a step and recalculate.
- Overview on the world map, detail on the local map, sidebar of steps.

## Non-goals

- Avoiding monsters. They are not obstacles in this game.
- Solving the pitch-black mine (below). It is one opaque hop.
- Per-player state: no savegame import, no tracking of quest progress.
- Routing across maps that have no world-map segment on the overview. They still get a sidebar and local maps; the overview shows only the placed maps (see Open items).

## Anti-goals

- A route through an exit pair that is not connected inside its map.
- A route that looks shortest but cannot be walked, so the player loses trust in the tool.

## Rules taken from the game

- **Walkability:** the game states it. Each map has a `Walkable` tile layer. A tile is walkable if the game says so. Monsters and objects are not obstacles.
- **Movement:** eight directions. Diagonal moves are allowed. Corner rules (can a diagonal step cut past a blocked tile?) must be copied from the game's own movement code, not guessed.
- **Exits:** a `mapchange` object has a rectangle, a target map and a `place`, the name of the arrival object on the target map. Arriving puts the player on that object.
- **Tile swaps:** `replace` objects (2,027 in the data) change tile layers when a quest-progress condition holds. This is how doors open. The build applies them as "solved" (see Doors and puzzles).
- **Height rule near Mount Galmore:** some adjacent walkable tiles cannot be crossed because they are meant to be at different heights. The owner does not yet know the mechanism. Finding it is the first step of the work (see Open items).

## Approaches

1. **Precomputed exit graph, walkable grids shipped (chosen).** The build flood-fills each map and emits a graph whose nodes are exits and arrival spots and whose edges are real walking distances, teleports, door swaps and the mine hop. The browser also loads each map's walkable grid as a bitmap. A query flood-fills the start and end maps, then runs Dijkstra on the graph. Clicking a step flood-fills that one map to draw the leg. Fast in the browser; the build does more and gets tests against real data.
2. **Grids only, all computed in the browser.** Less build output, but slower and more client logic. Rejected: blocker recalculation reruns the search often.
3. **A node per walkable tile.** About 1.2 million nodes. Rejected: too heavy for a tab.

## Design

### Build (data-build)

For every map, in order:

1. Parse the walkable layer into a grid. Apply "solved" tile swaps so the grid reflects a fully solved world.
2. Group the map's exits and arrival spots by connected region of walkable tiles (eight-way moves, with the game's corner rule). Only exits in the same region are linked.
3. For each linked pair, compute the walking distance in tiles and store it. A pair that is not linked gets no edge.
4. Join maps: an exit on map X with target map Y and place P becomes a zero-cost edge to the arrival spot P on Y.
5. Add teleport edges from script areas and conversation effects that change map (127 conversation effects, 3,089 script areas in the data). Each edge records its source so the sidebar can say how to trigger it.
6. Mark door-swap edges and teleports as blockable, each with a stable edge id.
7. Mark the pitch-black mine (`bwmfill*`, `ratdom_bwm1` and the maps joined to them by the randomized script `rnd_bwm7`) as one opaque hop from its entrance to its exit. Which maps belong to the hop is a builder call after reading the script.

Output: a new blob (graph, blockable-edge list, per-map walkable bitmaps), loaded when the Wayfinder page opens, like the maps blob. Size is measured against the first-load budget.

### Runtime (game-logic, pure Rust)

- `wayfinder` module: `Graph`, `shortest_path(start, end, blocked)`, where `start` and `end` are (map, tile) and `blocked` is a set of edge ids. Returns steps: walk leg (map, tiles), map change, teleport (with how), opaque hop.
- The cost is tiles walked. Map changes and teleports cost zero. The opaque hop costs its measured typical length (builder call).
- Start and end maps use a flood-fill from the chosen tile to reach exits and arrival spots in their region. A start or end tile in a region with no exit gives "No path found".

### Page (app)

- Pick start map and tile, end map and tile (tile picked by clicking the map; map picked by search).
- World-map overview with the route drawn over it.
- Sidebar with one entry per step. Each entry has a "this doesn't work for me" button for blockable steps. Clicking an entry opens that map with the leg drawn.
- Blocked edges are listed with an undo. Start, end and blocked edges live in the URL so a route can be shared.
- The opaque hop shows one step: "pitch-black mine: the route changes each playthrough". Nothing is drawn inside it.
- The old Ratdom Wayfinder page and its `ratdom_edges` data are removed once this works; Ratdom is covered by the general graph.

## Doors and puzzles

- Everything is assumed solved. A locked door counts as open. The player blocks a step if reality disagrees. The Ratdom doors are door-swap edges like any other.
- Blocking removes that edge only; the route is recomputed. Sidebar steps that depend on a quest condition show the condition name, linked to its page.

## Constraints

- Static site on GitHub Pages: everything runs in the browser, data is files.
- First-load budget in the spec (about 1 MB before WASM): the Wayfinder data loads only on its page.
- Pure functions in `game-logic` with native tests; browser tests for the page, as in the rest of the app.

## Open items (builder decides, or comes back to the owner)

1. **Mount Galmore height rule.** Find how the game stops movement between two walkable tiles at different heights (a tile property, a script area, or a movement rule in the game code), and model it as blocked moves in the grid. Start here, since it decides how the grid is built.
2. **Corner cutting on diagonal moves.** Read it from the game's movement code.
3. **Which maps are in the mine hop**, and its cost.
4. **Maps in no world-map segment** (about 386): the overview draws only placed maps. Proposal: the sidebar and local maps still work, and the overview shows a small note.
5. **Conflicting tile swaps.** Two swaps on the same area with opposite conditions (as with `height_up` and `height_down`) cannot both be "solved". The builder picks one rule and records it, checking the result against a few known routes.
6. **Teleport edges from conversations** need a rule for which conversation lists are reachable at all; the builder starts from the 127 map-changing effects and checks each by hand for the first pass.

## Verification

- Native tests on real data: unconnected exits (A with B and C with D) produce no A to C edge; a known door opens a route when solved and the route disappears when blocked; known routes across the Blackwater teleports; the mine hop appears as one step.
- Cross-check: for random pairs of tiles inside one map, the graph route equals a plain flood-fill distance.
- Browser tests: pick start and end, route and sidebar show, clicking a step opens the map, blocking a step changes the route.
