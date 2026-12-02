# Research scripts (throwaway)

Node scripts used during design to check the game data. They expect downloaded game data in `/tmp/atd` (conversation/monster/quest JSON from the game repo's `AndorsTrail/res/raw`), so they are references, not runnable as-is.

- `npc-hostility-analysis.js`: which NPCs can fight (reply `F`, `spawnAll` rewards).
- `quest-branch-inference.js`: rebuilds quest stage links from dialogue requirements/rewards (found it recovers only part of the graph).
- `gen-*.js`: generators for two of the HTML mockups in `docs/design/mockups`.
