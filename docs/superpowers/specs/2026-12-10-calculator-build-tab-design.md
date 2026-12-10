# Calculator Build tab (task 19): design

Plan: `docs/plans/2026-12-02-rust-frontend-rewrite.md` task 19. Spec: `docs/specs/2026-12-02-rust-frontend-rewrite-design.md` section 9. Mockup: `docs/design/mockups/page-9-calculator.html`.

## Intent

Players want to see what a character build does against a monster: damage per turn, turns to kill, HP lost per kill. The Build tab is that page. It replaces the old site's calculator, so old shared links must open and new links must open on the old site. The Calculator goes live (nav and Home) as soon as this task is done, with the Optimizer tab present but empty.

## Goals

- One page, `/calculator/`, two tabs. This task builds the Build tab; the Optimizer tab is a "coming soon" placeholder (tasks 20-22).
- Cards for Level (with level-up points), Equipment (slot grid with item icons, not dropdowns), Skills (including fortitude), Active conditions. An opponent picker with horde mode. A Results card pinned beside the build (damage/turn, turns to kill, HP change per kill, collapsible formulas, player stats).
- **Quest-granted skill levels are explicit.** Per skill, the grants the data lists for it (`Dataset::skill_grants`, each with its giver NPC) are shown as choices the user ticks. A ticked grant frees one level of that skill and lifts it to at least that level (`BuildSpec::quest_skills`). Nothing else makes a level free except a weapon or armor proficiency's first level (`firstLevelRequiresQuest`), as in `build_rules`. A ticked grant still needs the skill's own level requirement (a fortitude point needs level 5, 20, ...).
- State lives in the URL (`?b=`), plus Copy link, Export (base64 with copy button) and Import (paste a bare code, `?b=` value or a whole link). Ids the data no longer has are dropped and listed in a visible notice.
- The Calculator appears in the nav and on Home when this task ships.

## Non-goals

- The optimizer, its worker, pool and GPU (tasks 20-22). The optimizer config stays in the payload so a link round-trips, but nothing edits it yet.
- Skills the calculator does not model (barter, coinfinder, magicfinder, sporeImmunity, shadowBless, ...): they are reported as dropped on import, not editable.
- A full SEO treatment of the Calculator. (A small prerendered landing page and sitemap entry are in scope: a main-nav page must not answer 404 on Pages.)

## Anti-goals

- A build must never get a free skill level by assumption.
- A build must never spend more points than it has: level-up choices at most level-1, skill points at most the budget (`reconcile` enforces both). Spending fewer is always allowed and results always show; unspent points just add nothing. The UI shows how many are left, not a blocking prompt.
- Typing or clicking must not fill the browser history with one entry per change.

## Constraints

- The ported engine panics unless level-up choices sum to exactly level-1 (`level_up_choices_complete`). Under-spending is allowed, so that check is relaxed to "at most" (`apply_level_up_choices` in `combat/level_model.rs`: panic only when the sum is more than level-1). Unspent points add nothing, so results for exact sums are unchanged and the 150 vector cases still hold; add one native test for an under-spent build. `level_up_choices_complete` stays as a helper for the UI ("N points left").
- Engine, adapter, codec and `reconcile` already exist in `game-logic` (tasks 17-18) and are the only sources of truth; the tab does not re-implement them.
- `reconcile` must run after decoding and whenever the level changes; its `Reset` list is shown to the user when it removes something.
- Performance budget: recomputing results on each change must stay imperceptible; the engine call for one build against one monster is cheap, so no worker is needed.
- Follow the existing app patterns: `Router::query_param`, the detail/table icon components, the spoiler gate, the sticky layout of the Wayfinder page.

## Approaches considered

- **A. State logic in `game-logic`, thin Leptos views (chosen).** A native-testable `CalcState` (wrapping `BuildSpec`, opponent, horde) with pure operations: set level, set level-up choice, set skill level, tick or untick a grant, equip, add or remove a condition, `computable()`, `to_build()`. Trade-off: more structure up front; the new quest-grant rules get fast native tests.
- **B. Logic inside the components.** Faster start, but the rules end up spread over files only slow browser tests can check. Rejected.
- **C. Build in slices** (orthogonal to A, also chosen): 1 equipment, opponent and the pinned Results card; 2 level and skills with quest grants; 3 conditions; 4 share, Export and Import; 5 unhide nav and Home. Each slice is a working page and its own commit when the owner asks for commits.

## Decisions

- Owner: quest grants are explicit per-skill choices; approach A built in slices C; the Calculator is shown in the nav and Home now, with the Optimizer tab as a placeholder (owner overrode the proposal to wait until tasks 19-22 are done).
- My calls, open to correction:
  - File layout follows the plan (`pages/calculator/{mod,build_tab,level,equipment,skills,conditions,results,share}.rs`), plus `game-logic/src/calc_state.rs` for the state.
  - The URL is rewritten with replace-state (no new history entry per change); one `RwSignal<CalcState>` is the single source for the page and the URL.
  - A grant is listed under its skill as "<giver NPC>" (or "unknown source" when givers is empty); when a skill has several grants they are separate checkboxes.
  - The equipment slot grid shows the item icon (atlas) and name; clicking opens a searchable picker limited to items that fit the slot.
  - Tests: native tests for `CalcState` (including: unticking a grant lowers the skill level only if it was above what skill points pay for; tick of an unreachable grant is refused), browser tests as in the plan (`changing_weapon_updates_damage_per_turn`, `results_card_stays_pinned_on_scroll`, `copy_link_contains_b_param`, `import_of_old_link_loads_build`, `import_with_removed_id_shows_notice_listing_it`) plus one for ticking a grant.
  - Export shows the same encoding as the link; new exports add no version field (the format has none; `encode_build` takes no version).

## Left to the builder

Exact visual layout within the mockup's style, the condition picker's UX (magnitude input and limits), wording of the notices, and how the Results card collapses on narrow screens.
