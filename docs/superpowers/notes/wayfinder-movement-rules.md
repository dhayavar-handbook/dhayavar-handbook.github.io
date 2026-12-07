# Wayfinder: movement rules from the game

Source: the game repository at the commit this site is built from (`e4511a05bc37938ac78bdf18b0a05eb813d546ee`), files under `AndorsTrail/app/src/main/java/com/gpl/rpg/AndorsTrail/`. The cached checkout holds only `res/`, so these were read from the upstream sources at that commit.

## (a) Diagonal moves and corners

`controller/MovementController.java`, `tryWalkablePosition` (line 237) and `moveToNextIfPossible` (line 271): a step is allowed when the **target tile** is walkable (`LayeredTileMap.isWalkable`, line 60; out of the map is not walkable) and no active key area containing the target refuses the player (see (b)). The two tiles beside a diagonal step are never looked at, so **a diagonal step may cut past blocked tiles**. Monsters and loot do not block movement (the monster check at lines 248-257 only applies to the optional "aggressiveness" setting, which the Wayfinder ignores).

Rule for `Grid`: eight neighbours, each a step of cost 1, allowed iff the target tile is walkable and not blocked by a key area (below).

## (b) The "different heights" mechanism: key areas switched by script areas

The movement code has no notion of height. What stops you is a **key area** (`type="key"` object, 291 maps contain at least one):

- `MovementController.moveToNextIfPossible` (lines 275-282): for every **active** key area that contains the target tile, `MapController.canEnterKeyArea` (line 171) evaluates the area's requirement. If it is not fulfilled the step is refused (the key area's phrase is shown). This applies to every tile of the area, whichever neighbour the player comes from, so moves between two tiles that are both inside the area are refused too.
- Object groups (the TMX `objectgroup` name) can start inactive (`<property name="active" value="false"/>` on the group, `TMXMapTranslator.java` lines 75-87). `activateMapObjectGroup` / `deactivateMapObjectGroup` conversation rewards switch a group (`PredefinedMap.java` lines 229-255). Script areas on the map run those rewards when the player stands on them.
- Example, `waytogalmore0` (Mount Galmore's entrance): group `Keys_fix_stn_skeletons` starts inactive. Script area `fix_stn_skeletons_50` (rect x640 y512 w288 h192, tiles x20-28, y16-21) runs phrase `fix_stn_skeletons_50`, which activates the group; `fix_stn_skeletons_60` (x672 y704 w64 h32) deactivates it. The group holds key areas such as `fix_stn_skeletons_1` (x544 y576 w128 h64, tiles x17-20, y18-19) whose requirement (`questProgress andor` value 1, negated) is never met: quest `andor` stage 1 is given at the start of the game, so a negated check on it always fails. This is the map makers' standard "invisible wall" (241 key areas use it); the area blocks entry whenever its group is active.

So the height rule is **state-dependent**: whether a tile is enterable depends on which script areas the player has stood on. A static grid cannot hold it.

**Ruling for W3/W4 (provisional, owner to confirm):** model key areas in two layers.

1. `WalkBitmap.blocked_moves` holds only what is true in every state. Key areas in a group that starts active and has no deactivating script on the map block entry into their tiles unconditionally when their requirement is unfulfillable in the solved world (see (d)).
2. Key areas in a group that a script area switches are **not** put in the grid. Instead the build records them as a per-map list of `(group, tiles, activating script rect, deactivating script rect)` and the graph treats entering such a map's gated region as unrouted: the route is not allowed to pass through a gated tile, and the step list says "this map has a switched barrier". This is a conservative first version; it never produces an unwalkable route and may miss a shorter walkable one.

If the owner wants exact handling later, the state (group on or off) becomes part of the search state on that map only.

Six tile pairs for W4's `galmore_height_pairs` test, in `waytogalmore0` (tile = pixel / 32; moving from the first tile to the second). Walkability of the end tiles itself must be checked against the layer in W4; these pairs assume both tiles are walkable and test only the key-area rule, with group `Keys_fix_stn_skeletons` **active**:

| Map | From | To | Expected |
| --- | --- | --- | --- |
| waytogalmore0 | (16,18) | (17,18) | not crossable (enters `fix_stn_skeletons_1`) |
| waytogalmore0 | (17,17) | (17,18) | not crossable (enters it from above) |
| waytogalmore0 | (18,18) | (19,18) | not crossable (both inside it) |
| waytogalmore0 | (16,17) | (17,17) | crossable (outside every key area of the group) |
| waytogalmore0 | (16,20) | (17,20) | crossable (below the area, y20) |
| waytogalmore0 | (21,19) | (21,18) | crossable (right of the area, x21) |

With the group **inactive** (the starting state) all six are crossable.

## (c) Where the player lands after a map change

`MapController.handleMapEvent` (line 71-77) and `MovementController.placePlayerAt` (line 95): the player is placed at the arrival object's top-left tile plus an offset:

`arrival = place.topLeft + (min(dx, place.w-1), min(dy, place.h-1))` where `(dx, dy)` is the position of the tile the player stepped on **inside the exit's own rectangle** (`position - exit.topLeft`).

Consequences for the graph:

- An exit with a rectangle bigger than one tile does not have a single arrival tile; the arrival depends on which tile of the exit was entered. W4 therefore uses one node per **walkable tile of each exit rectangle**, not one per exit (about 13,000 nodes instead of 4,187).
- The target `place` is looked up as an object of type `newmap` (the same kind as the exit) by name on the target map (`PredefinedMap.findEventObject`); a missing place, or an inactive one, means the exit does nothing.
- Conversation `mapchange` rewards (127 of them) call the same placement with their `rewardID` as the place name and `mapName` as the map; the offset used by that path was **not verified** here (W5 reads `ConversationController` for it).
- If an arrival tile is not walkable the game relocates the player (`moveBlockedActors`, line 321); W4 drops such an edge and records a build warning.

## (d) Which tile swaps count as "solved"

`TMXMapTranslator.java` lines 313-345 and `MapController.applyReplacements` (line 199): every `replace` object becomes a replaceable section with a requirement; when its requirement holds the layers named by its properties (`Ground`, `Objects`, `Walkable`, `Top`, ...) are copied over the area. The `Walkable` property names a layer to take the walkable tiles from; without it a swap leaves walkability alone. Sections apply in file order, and applying one un-applies earlier overlapping ones so a later swap wins.

Walkable layer: a tile with gid > 0 is **not** walkable; all other tiles (including the whole map when there is no `walkable` layer) are walkable (`transformWalkableMapLayer`, line 418).

Requirement checks (`ConversationController.canFulfillRequirement`, line 388): `questProgress` means the player has **exactly that stage** in the quest's progress history (`hasExactQuestProgress`). Other types: items, skills, `wear`, `random`, and so on.

**Ruling for W4 (provisional):** the "solved world" has every quest stage of every quest in the player's history. So:

- `questProgress` with value v: fulfilled; with `requireNegation` true: not fulfilled.
- A replace object with no explicit requirement properties takes its requirement from its name (`<quest id>:<value>`, as in `dds_nd:3`), same rule.
- `random` and any non-quest requirement (item, wear, skill): treated as **not fulfilled** (the swap is not applied). This keeps the route to things that need no special state; the owner can widen it.
- Swaps are applied in file order with later ones overriding earlier overlapping ones, as the game does.
- Opposite pairs such as `height_up` / `height_down` in `elm_4f_1` resolve by this rule: `height_up` (requires `bwm72_beginning` stage 36) is applied, `height_down` (same requirement, negated) is not.

The same solved-world rule decides key-area requirements in (b): an unmet requirement means the key area blocks.
