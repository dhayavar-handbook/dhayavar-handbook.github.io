# Calculator Build Tab Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The `/calculator/` page with a working Build tab (level, equipment, skills with explicit quest grants, conditions, opponent, pinned Results card, share link/export/import), an empty Optimizer tab, and the Calculator shown in the nav and on Home.

**Architecture:** All rules live in `game-logic` as a native-testable `CalcState` over the existing `BuildSpec`/`Payload` (codec, `reconcile`, combat adapter from tasks 17-18); Leptos views are thin. One `RwSignal<CalcState>` is the page's state and is mirrored to `?b=` with replace-state.

**Tech Stack:** Rust, Leptos (csr), `dhayavar-game-logic`, `wasm-bindgen-test` (headless Edge) for browser tests.

**Spec:** `docs/superpowers/specs/2026-12-10-calculator-build-tab-design.md` (also `docs/specs/2026-12-02-rust-frontend-rewrite-design.md` section 9, mockup `docs/design/mockups/page-9-calculator.html`). The old site's behaviour is in `C:\Users\miloy\dev\andors-trail-wiki\worktrees\feature\optimizer-gpu-random-search\src\components\calculator\` and `...\utils\combat\skillData.js`.

## Global Constraints

- Work on `main`, no branches or worktrees. Commits are local, and must carry no Claude trailer and no personal identity (owner rule); the steps below say "commit" for that.
- Never spend more points than available: level-up choices at most level-1, skill points at most `skill_point_budget(level)`. Spending fewer is allowed and results still show.
- A level is free only by a ticked grant in `BuildSpec::quest_skills` that exists in `Dataset::skill_grants` and names that skill, or the first level of a proficiency (`build_rules::free_levels`). Never by assumption.
- The share format is the old site's (`codec.rs`); `encode_build` has no version argument. Do not change `codec.rs` output for existing payloads.
- The URL is rewritten with `replace_state`, never one history entry per change.
- Engine numbers must stay identical for exact-sum builds (`crates/game-logic/tests/combat.rs`, 150 cases).
- Calculator skills are the 32 ids in `combat::skill_data::skill_ids::ALL`.
- Browser tests are in `crates/app/tests/calculator.rs`, in the style of `tests/wayfinder.rs` (copy its `Page`, `open_ds`, `ensure_stylesheet` helpers). Run: `cargo test -p dhayavar-app --target wasm32-unknown-unknown --test calculator` with `MSEDGEDRIVER` set (see README). Native: `cargo test -p dhayavar-game-logic`.

## Review Focus

Failure modes the spec implies; each has a test in the task named.

- An old link whose opponent, equipped item or condition no longer exists: the page opens with the rest of the build and lists what was dropped (Tasks 3, 7).
- Level 1 and the level lowered below what a ticked grant or fortitude point needs: `reconcile` runs, the notice names what was reset (Tasks 3, 5).
- Unkillable opponent (damage per turn 0): results show "cannot kill", not NaN or a crash (Task 4).
- Horde size below 2 or not a number: treated as horde off or clamped to 2, never a panic (Tasks 3, 4).
- `?b=` that is garbage: page opens with an empty build and a notice, no crash (Task 7).
- Unticking a grant while the skill sits at a level only the grant paid for: the level drops by one, never below what points pay (Tasks 3, 5).

---

### Task 1: Engine accepts under-spent level-up choices

**Files:** Modify `crates/game-logic/src/combat/level_model.rs` (`apply_level_up_choices`); Test `crates/game-logic/tests/combat.rs`.

**Interfaces:** Produces: `apply_level_up_choices` no longer panics when `sum < level-1`; still panics when `sum > level-1`.

- [ ] **Step 1:** Test `under_spent_level_up_choices_add_nothing`: level 5 with choices `{health:1,..0}` gives `max_hp` 30.0 (25 + 5) and equals the stats of a level-5 build with the same choice plus 3 unspent; a second test `over_spent_level_up_choices_panic` (`#[should_panic]`) with level 2 and 2 points.
- [ ] **Step 2:** Run `cargo test -p dhayavar-game-logic --test combat under_spent` and see it fail with the panic message.
- [ ] **Step 3:** Change the check to `chosen > num_choices` and update the comment above the function (unspent points add nothing; more than the level gives is a caller error).
- [ ] **Step 4:** Run `cargo test -p dhayavar-game-logic`; all pass (the 150 vector cases included).
- [ ] **Step 5:** Commit `combat: allow level-up points to stay unspent`.

### Task 2: Skill metadata and level-up requirements

**Files:** Create `crates/game-logic/src/skill_meta.rs`; Modify `crates/game-logic/src/lib.rs` (`pub mod skill_meta;`); Test `crates/game-logic/tests/skill_meta.rs`.

**Interfaces:** Produces:
```rust
pub enum SkillCategory { General, WeaponProficiency, ArmorProficiency, Fightstyle }
pub struct SkillMeta { pub id: &'static str, pub name: &'static str, pub category: SkillCategory, pub max_level: Option<u32> }
pub fn skill_meta(id: &str) -> Option<&'static SkillMeta>
pub fn all_skills() -> &'static [SkillMeta]            // the 32 ids, in the old SKILL_META order
pub struct SkillContext<'a> { pub level: u32, pub skill_levels: &'a BTreeMap<String,u32>, pub max_hp: Option<f64>, pub block_chance: Option<f64> }
pub fn unmet_requirement(skill: &str, requested: u32, ctx: &SkillContext) -> Option<String> // None = allowed; text as the old describeUnmetRequirement
```
Port `SKILL_META` (names, categories, max levels) and `LEVELUP_REQUIREMENTS` verbatim from the old `skillData.js`. A `stat` requirement is treated as met when the stat is `None`. Fortitude has no entry here (handled by `build_rules` fortitude helpers).

- [ ] **Step 1:** Tests: `all_skills_are_the_32_codec_ids` (same set as `skill_ids::ALL`); `names_and_caps_match_the_old_table` (spot checks: `speed` "Combat Speed" max 2, `barkSkin` max 5, `weaponProficiencyDagger` "Dagger proficiency" max 3, `evasion` max 4, `weaponDmg` no cap); `cleave_needs_accuracy_and_hard_hit` (level 1 with neither: `Some("Requires Weapon Accuracy level 1")`; with both at 1: `None`); `specialization_needs_character_level_45` (`Some("Requires character level 45")` at level 44); `bark_skin_block_chance_is_checked_only_when_known`.
- [ ] **Step 2:** Run `cargo test -p dhayavar-game-logic --test skill_meta`, see it fail (module missing).
- [ ] **Step 3:** Implement as a `static` table plus a requirement table; requirement value is `requested * every + initial`.
- [ ] **Step 4:** Run the tests; pass.
- [ ] **Step 5:** Commit `calculator: skill names, caps and level-up requirements`.

### Task 3: `CalcState`

**Files:** Create `crates/game-logic/src/calc_state.rs`; Modify `lib.rs` (`pub mod calc_state;`); Test `crates/game-logic/tests/calc_state.rs`.

**Interfaces:** Consumes `codec::{Payload, BuildSpec, DecodeResult, DroppedRef, encode_query, decode_build, SLOTS}`, `build_rules::{reconcile, Reset, skill_point_budget, skill_points_spent, level_up_points, level_up_points_spent, free_levels, claimed_levels, fortitude_min_level}`, `skill_meta`, `combat::adapter::{Library, compute_summary, monster_from_actor}`, `combat::stat_engine::resolve_player_stats`. Produces:
```rust
pub struct CalcState { pub payload: Payload, pub notices: Vec<Notice> }
pub enum LevelUpStat { Health, AttackChance, AttackDamage, BlockChance }
pub enum Notice { Reset(Reset), Dropped(DroppedRef), BadLink(CodecError) }
impl CalcState {
    pub fn new() -> Self;                                                     // default payload, level 1
    pub fn from_query(search: &str, ds: &Dataset) -> Self;                    // empty/absent b= -> new(); bad -> new() + BadLink; decoded -> reconcile, Dropped + Reset notices
    pub fn to_query(&self) -> String;                                          // codec::encode_query(&payload)
    pub fn set_level(&mut self, level: u32, ds: &Dataset);                     // clamps 1..=max level, then reconcile
    pub fn set_level_up_choice(&mut self, stat: LevelUpStat, points: u32);     // refuses (no change) if it would exceed level-1
    pub fn level_up_points_left(&self) -> u32;
    pub fn skill_points_left(&self, ds: &Dataset) -> u32;
    pub fn set_skill_level(&mut self, skill: &str, level: u32, ds: &Dataset, stats: &SkillStats) -> Result<(), String>; // Err = unmet requirement or no point left or above cap; never changes the build on Err
    pub fn grants_for(&self, skill: &str, ds: &Dataset) -> Vec<GrantChoice>;   // GrantChoice { id, giver_names: Vec<String>, ticked: bool }
    pub fn set_grant(&mut self, grant_id: &str, ticked: bool, ds: &Dataset) -> Result<(), String>; // unknown id or one the level requirement forbids -> Err; ticking lifts the skill to >= claimed count; unticking lowers the skill by 1 only if points could not pay for it
    pub fn equip(&mut self, slot: &str, item: Option<&str>);
    pub fn slot_accepts(ds: &Dataset, slot: &str, item: &dhayavar_model::Item) -> bool;
    pub fn set_opponent(&mut self, id: Option<&str>);
    pub fn set_horde(&mut self, enabled: bool, size: u32);                      // size clamped to >= 2
    pub fn add_condition(&mut self, id: &str, magnitude: f64);  pub fn remove_condition(&mut self, id: &str);
    pub fn results(&self, lib: &Library, ds: &Dataset) -> Option<CalcResults>; // None when no opponent chosen (or opponent id unknown)
}
pub struct CalcResults { pub summary: CombatSummary, pub stats: PlayerStats, pub turns_to_kill: f64 /* INFINITY if damage_per_turn is 0 */ }
pub struct SkillStats { pub max_hp: Option<f64>, pub block_chance: Option<f64> }  // from the current resolved stats, for stat requirements
```
`to_build(&self) -> combat::model::Build` is private to the module (maps `BuildSpec` to the engine's `Build`, skill levels to `f64`, `Equipment` from the slot map). `turns_to_kill` is the monster's max HP divided by `damage_per_turn`. `slot_accepts` compares the item's category `inventory_slot` with the slot; `leftring` and `rightring` both accept the ring category (check the dataset's slot name for rings and the old `SlotPicker.jsx`).

- [ ] **Step 1:** Tests (use a small hand-built `Dataset` with items, a monster, conditions and two `SkillGrant`s):
  - `new_state_has_level_one_and_no_results_without_opponent`.
  - `under_spent_build_still_has_results` (level 5, one level-up point spent, opponent set: `results().is_some()`).
  - `level_up_choice_over_the_level_is_refused`.
  - `skill_level_needs_a_point` (level 4 gives 1 point: raising `dodge` to 1 works, to 2 is `Err`, build unchanged).
  - `ticked_grant_frees_a_level_and_lifts_the_skill` (level 1, tick a `dodge` grant: `dodge` is 1, `skill_points_left` unchanged).
  - `unticking_a_grant_lowers_the_skill_only_when_unpaid` (grant ticked with `dodge` 1 and 0 points: unticking gives `dodge` 0; with a point spent to reach 2, unticking gives 1).
  - `unknown_grant_id_is_refused`.
  - `lowering_the_level_reconciles_and_notices` (fortitude point at level 5, set level 4: point removed, `Notice::Reset(FortitudePoints{removed:1})`).
  - `horde_size_is_clamped_to_two`.
  - `opponent_that_cannot_be_killed_has_infinite_turns` (monster with huge block, player unarmed with 0 damage: `turns_to_kill == f64::INFINITY`).
  - `turns_to_kill_matches_loss_per_kill_over_loss_per_turn` (non-horde, `hp_loss_per_turn > 0`: equal within 1e-9; if the engine's relation differs, use the engine's definition and say so in the test comment).
  - `from_query_with_garbage_gives_new_state_and_a_notice`; `from_query_drops_unknown_opponent_item_and_condition_with_notices` (use a payload encoded by `encode_build` naming ids absent from the dataset).
  - `to_query_round_trips_through_from_query`.
- [ ] **Step 2:** Run `cargo test -p dhayavar-game-logic --test calc_state`; fails (module missing).
- [ ] **Step 3:** Implement `calc_state.rs` using the interfaces above; every mutating function ends with `reconcile` when it can change what fits. Keep `notices` for the load-time resets only (the page clears them on the next edit).
- [ ] **Step 4:** Run the tests; pass. Run `cargo test -p dhayavar-game-logic` fully.
- [ ] **Step 5:** Commit `calculator: build state with quest-grant rules`.

### Task 4: Page shell, equipment, opponent, Results (slice 1)

**Files:** Create `crates/app/src/pages/calculator/{mod,build_tab,equipment,results,opponent}.rs`; Modify `crates/app/src/pages/mod.rs` (add `pub mod calculator;` and `Some(Route::Calculator) => calculator::CalculatorPage().into_any(),` before the Placeholder arm); Modify `style/app.css`; Test `crates/app/tests/calculator.rs`.

**Interfaces:** Consumes `CalcState`, `Library::from_dataset` (built once per dataset in `StoredValue`), `use_router`, `data::use_dataset`, `pages::common::with_data`, `Icon`. Produces: `CalculatorPage` (tabs Build / Optimizer; Optimizer shows "Coming soon"), `provide_context`-free: one `RwSignal<CalcState>` created in `mod.rs` and passed down as a prop; an effect writes `state.to_query()` with `history.replace_state_with_url` and updates the router's query (add `Router::replace(&self, target: &str)` to `router.rs`, the same as `navigate` but with `replace_state` and no scroll reset). Data attributes the tests use: `data-calculator`, `data-slot="<slot>"`, `data-slot-item`, `data-opponent`, `data-result="damage-per-turn"`, `data-result="turns-to-kill"`, `data-result="hp-per-kill"`, `data-results-card`.
UI: slot grid of the nine `SLOTS` (icon and name; click opens a searchable list of `slot_accepts` items plus "Empty"); opponent searchable select over monsters (`!is_person()`), horde checkbox and size; Results card `position: sticky; top: <below nav>` beside the build (stacks on narrow screens), showing damage per turn, turns to kill ("about N", or "cannot kill"), HP change per turn and per kill (signs and colours as the old `ResultsPanel`), difficulty label, the collapsible formulas text of the old panel, and the player stats list. With no opponent: "Select an opponent to see combat results." Level-up and skill pickers come in Task 5; until then the state is level 1.

- [ ] **Step 1:** Browser tests in `calculator.rs`: `changing_weapon_updates_damage_per_turn` (dataset with two weapons and a monster; open `/calculator/`, pick opponent, read `data-result="damage-per-turn"`, equip weapon A then B, text differs); `results_card_stays_pinned_on_scroll` (scroll the page 400 px; the card's `getBoundingClientRect().top` is unchanged and above the viewport bottom); `calculator_url_gets_a_b_param_after_a_change_without_new_history_entry` (history length before equals after); `unkillable_opponent_says_cannot_kill`; `optimizer_tab_is_a_placeholder`.
- [ ] **Step 2:** Run `cargo test -p dhayavar-app --target wasm32-unknown-unknown --test calculator`; fails (no page).
- [ ] **Step 3:** Implement the files; the page reads its initial state with `CalcState::from_query(&router.search(), &ds)` once the dataset is ready.
- [ ] **Step 4:** Run the browser tests and `cargo test -p dhayavar-app` (native); pass.
- [ ] **Step 5:** Commit `calculator: equipment, opponent and pinned results`.

### Task 5: Level, level-up points, skills and quest grants (slice 2)

**Files:** Create `crates/app/src/pages/calculator/{level,skills}.rs`; Modify `build_tab.rs`; Test `crates/app/tests/calculator.rs`.

**Interfaces:** Consumes `CalcState::{set_level, set_level_up_choice, level_up_points_left, skill_points_left, set_skill_level, grants_for, set_grant}`, `skill_meta::{all_skills, unmet_requirement}`, `SkillStats` from the results' `stats` (or `None` when no stats yet). Produces data attributes `data-level`, `data-points-left="level-up"`, `data-points-left="skill"`, `data-skill="<id>"`, `data-skill-plus`, `data-skill-minus`, `data-grant="<grant id>"`.
UI: Level card (number input, four level-up steppers with "N points left"); Skills card grouped by `SkillCategory`, each row with name, level, +/- (the "+" disabled with the `unmet_requirement` text as its title when not allowed, or when no point is left, or at the cap), fortitude shown as its own row of per-point levels (using the `build_rules` fortitude helpers; a point needs `fortitude_min_level(n)`), and under each skill that has grants one checkbox per grant labelled by the giver NPC names ("unknown source" when none). A notice bar lists `Notice::Reset` texts after load.

- [ ] **Step 1:** Browser tests: `ticking_a_grant_raises_the_skill_without_spending_a_point` (level 1, grant for `dodge`; tick; `dodge` row reads 1, skill points left unchanged); `skill_plus_is_disabled_with_a_reason_when_requirement_unmet` (cleave "+" disabled, title contains "Requires Weapon Accuracy level 1"); `plus_is_disabled_when_no_skill_point_is_left`; `level_up_points_left_counts_down_and_results_show_while_some_are_unspent`; `lowering_level_resets_fortitude_and_shows_a_notice`.
- [ ] **Step 2:** Run; fail.
- [ ] **Step 3:** Implement; all rules come from `CalcState`, components only call it and show `Err` strings in the row's title.
- [ ] **Step 4:** Run browser and native tests; pass.
- [ ] **Step 5:** Commit `calculator: level, skills and quest grants`.

### Task 6: Active conditions (slice 3)

**Files:** Create `crates/app/src/pages/calculator/conditions.rs`; Modify `build_tab.rs`; Test `crates/app/tests/calculator.rs`.

**Interfaces:** Consumes `CalcState::{add_condition, remove_condition}`. Produces `data-condition="<id>"`, `data-condition-add`. UI: searchable picker over `ds.conditions`, a magnitude input (default 1), a list of active conditions with remove buttons; see old `ConditionsPanel.jsx` for which conditions are offered.

- [ ] **Step 1:** Browser tests: `adding_a_condition_changes_results` (a +damage condition raises damage per turn); `removing_a_condition_restores_results`.
- [ ] **Step 2:** Run; fail. **Step 3:** Implement. **Step 4:** Run; pass.
- [ ] **Step 5:** Commit `calculator: active conditions`.

### Task 7: Share: Copy link, Export, Import (slice 4)

**Files:** Create `crates/app/src/pages/calculator/share.rs`; Modify `mod.rs`/`build_tab.rs`; Test `crates/app/tests/calculator.rs` and `crates/game-logic/tests/calc_state.rs`.

**Interfaces:** Consumes `CalcState::{from_query, to_query}`, `codec::encode_build`, `decode_build`. Produces `CalcState::import(&mut self, text: &str, ds: &Dataset) -> Result<(), CodecError>` (accepts bare code, `?b=` or a whole URL; replaces the build; fills `notices` with `Dropped` and `Reset`; on `Err` leaves the state unchanged), plus `data-share="copy-link"`, `data-share="export"`, `data-share-code`, `data-share="import-box"`, `data-share="import"`, `data-notice`. Copy link writes `location.origin + path + to_query()` to the clipboard; Export shows `encode_build` text with a copy button; Import shows the dropped-ids notice naming each id and where it was used.

- [ ] **Step 1:** Native test `import_of_old_site_link_loads_build` (use the `tests/vectors/old_links.json` links); `import_error_leaves_state_unchanged`. Browser tests: `copy_link_contains_b_param` (the link field/clipboard text contains `?b=`); `import_of_old_link_loads_build`; `import_with_removed_id_shows_notice_listing_it`; `garbage_b_param_opens_empty_build_with_a_notice`.
- [ ] **Step 2:** Run; fail. **Step 3:** Implement. **Step 4:** Run all; pass.
- [ ] **Step 5:** Commit `calculator: copy link, export and import`.

### Task 8: Show the Calculator (slice 5)

**Files:** Modify `crates/game-logic/src/routes.rs` (`NAV` to 8 entries, Calculator before Wayfinder; remove the "hidden" comment; fix the route tests that count or list nav entries); `crates/app/src/pages/home.rs` (`tiles`: `("calculator", "Calculator", Route::Calculator, None)` before Wayfinder); `crates/data-build/src/prerender.rs` (frame nav gets the Calculator link; `Route::Calculator` gets a small landing page, a sitemap entry and a `WebApplication` JSON-LD like the Wayfinder's, replacing `=> return None`); `crates/game-logic/src/seo.rs` (Calculator title and description for the Build tab); `docs/PROGRESS.md`; `docs/superpowers/specs/2026-12-10-calculator-build-tab-design.md` (the "no prerendered page" non-goal is reversed: a main-nav page must not answer 404 on Pages).

- [ ] **Step 1:** Update tests first: `routes.rs` nav tests expect 8 entries; `crates/data-build/tests/prerender.rs` add `prerender_writes_a_calculator_page_in_the_sitemap` (path `calculator/index.html`, h1, canonical, in `sitemap.xml`, nav link present on other pages); a Home browser test in `tests/pages.rs` for the Calculator tile.
- [ ] **Step 2:** Run `cargo test --workspace`; the new tests fail.
- [ ] **Step 3:** Implement the changes above.
- [ ] **Step 4:** Run `cargo test --workspace` and the browser suites; pass. Run `cargo xtask prerender` on a built `dist/` if available and check `calculator/index.html` exists.
- [ ] **Step 5:** In `docs/PROGRESS.md` mark task 19 done with test counts and what is still open (manual check of the page on real data, optimizer tab empty); commit `calculator: show the page in the nav and Home`.

---

## Self-review notes

- Spec coverage: cards (Tasks 4-6), opponent and horde (4), pinned Results (4), explicit grants (3, 5), under-spend rule (1, 3, 5), `?b=` sync with replace-state (4), copy/export/import with notice (7), nav and Home (8), Optimizer placeholder (4). The only deviation from the approved design is Task 8's prerendered Calculator page (non-goal reversed, reason above); tell the owner.
- Names used across tasks (`CalcState`, `Notice`, `GrantChoice`, `SkillStats`, `CalcResults`, `Router::replace`) are defined in Task 3 and Task 4.
- Left to the builder: visual layout inside the mockup's style, wording of notices, the condition picker's offered list, narrow-screen collapse of the Results card.
