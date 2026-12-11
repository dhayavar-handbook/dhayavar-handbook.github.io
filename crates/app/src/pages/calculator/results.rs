//! The Results card, pinned beside the build.

use dhayavar_game_logic::calc_state::{CalcResults, CalcState};
use dhayavar_game_logic::combat::stat_engine::PlayerStats;
use dhayavar_game_logic::combat::adapter::Library;
use crate::icon::Icon;
use dhayavar_game_logic::routes::Route;
use dhayavar_model::Dataset;
use leptos::prelude::*;
use std::rc::Rc;

fn difficulty_color(label: &str) -> &'static str {
    match label {
        "veryeasy" => "#2e7d32",
        "easy" => "#66bb6a",
        "normal" => "#fbc02d",
        "hard" => "#ef6c00",
        "veryhard" => "#c62828",
        "impossible" => "#9c27b0",
        _ => "#888888",
    }
}

/// `+1.50`, `-3.00`, or `−∞ (cannot kill)`; the colour says which way it went.
fn change(value: f64) -> (String, &'static str) {
    if value == f64::NEG_INFINITY {
        return ("−∞ (cannot kill)".to_string(), "#ef5350");
    }
    let sign = if value >= 0.0 { "+" } else { "" };
    (format!("{sign}{value:.2}"), if value >= 0.0 { "#66bb6a" } else { "#ef5350" })
}

fn turns_text(turns: f64) -> String {
    if turns.is_infinite() {
        "cannot kill".to_string()
    } else if (turns - turns.round()).abs() < 1e-9 {
        format!("{}", turns.round())
    } else {
        format!("about {turns:.1}")
    }
}

const FORMULAS: [(&str, &str); 3] = [
    ("Damage per turn", "hit chance × average damage per successful hit × attacks per turn, where attacks per turn = ⌊max AP ÷ attack cost⌋."),
    ("HP change per turn", "your HP regen per turn (from active conditions) − the opponent's damage per turn against you."),
    (
        "HP change per kill",
        "(your HP regen per turn × turns to kill the opponent) + on-kill HP bonuses (e.g. Corpse Eater) − (the opponent's damage per turn × turns to kill).",
    ),
];
const HORDE_FORMULA: &str = "a dead enemy is instantly replaced, so every enemy attacks you every turn, forever. On-kill HP/AP/condition bonuses are also folded into the per-turn number, at the rate kills actually happen.";

#[component]
pub fn ResultsCard(state: RwSignal<CalcState>, ds: Rc<Dataset>, lib: Rc<Library>) -> impl IntoView {
    let ds = StoredValue::new_local(ds);
    let lib = StoredValue::new_local(lib);
    let results = move || state.with(|s| ds.with_value(|ds| lib.with_value(|lib| s.results(lib, ds))));
    let horde = move || state.with(|s| s.payload.horde_config.enabled);
    let body = move || match results() {
        None => view! { <p data-no-opponent>"Select an opponent to see combat results."</p> }.into_any(),
        Some(r) => result_view(&r).into_any(),
    };
    // The player stats need no opponent, so they are always shown.
    let stats = move || state.with(|s| lib.with_value(|lib| s.player_stats(lib)));
    view! {
        <aside class="card calc-results" data-results-card>
            <h2>"Results"</h2>
            {body}
            {move || stats_view(&stats())}
            {move || conditions_view(state, ds)}
            <details data-formulas>
                <summary>"Formulas"</summary>
                {FORMULAS.iter().map(|(name, text)| view! { <p><strong>{*name}</strong>" = "{*text}</p> }).collect_view()}
                {move || horde().then(|| view! { <p><strong>"Horde mode"</strong>": "{HORDE_FORMULA}</p> })}
            </details>
        </aside>
    }
}

fn result_view(r: &CalcResults) -> impl IntoView {
    let s = &r.summary;
    let per_turn = change(s.hp_gain_per_turn - s.hp_loss_per_turn);
    let per_kill = change(if s.hp_loss_per_kill.is_infinite() { f64::NEG_INFINITY } else { s.hp_gain_per_kill - s.hp_loss_per_kill });
    view! {
        <div data-results>
            <p class="calc-difficulty" style=format!("color:{}", difficulty_color(s.difficulty_label))>{format!("Difficulty: {} ({})", s.difficulty_label, s.difficulty)}</p>
            <p>"Damage per turn: "<span data-result="damage-per-turn">{format!("{:.2}", s.damage_per_turn)}</span></p>
            <p>"Turns to kill: "<span data-result="turns-to-kill">{turns_text(r.turns_to_kill)}</span></p>
            <p>"HP change per turn: "<span data-result="hp-per-turn" style=format!("color:{}", per_turn.1)>{per_turn.0}</span></p>
            <p>"HP change per kill: "<span data-result="hp-per-kill" style=format!("color:{}", per_kill.1)>{per_kill.0}</span></p>
        </div>
    }
}

fn stats_view(st: &PlayerStats) -> impl IntoView {
    let rows = [
        ("Max HP", st.max_hp),
        ("Max AP", st.max_ap),
        ("Attack chance", st.attack_chance),
        ("Block chance", st.block_chance),
        ("Damage resistance", st.damage_resistance),
        ("Critical skill", st.critical_skill),
        ("Critical multiplier", st.critical_multiplier),
        ("Attack cost", st.attack_cost),
        ("Move cost", st.move_cost),
    ];
    view! {
        <div data-player-stats-block>
            <h3>"Player stats"</h3>
            <ul class="calc-stats" data-player-stats>
                <li>{format!("Damage potential: {}-{}", st.damage_potential.min, st.damage_potential.max)}</li>
                {rows.into_iter().map(|(label, v)| view! { <li>{format!("{label}: {v}")}</li> }).collect_view()}
            </ul>
        </div>
    }
}

/// The conditions in effect on the player, and the ones the build can inflict, each with its icon and a link.
fn conditions_view(state: RwSignal<CalcState>, ds: StoredValue<Rc<Dataset>, LocalStorage>) -> impl IntoView {
    let shown = |_id: &str, m: f64| super::conditions::magnitude_text(m);
    let chip = move |id: String| {
        let found = ds.with_value(|ds| ds.conditions.iter().find(|c| c.id == id).map(|c| (c.name.clone(), c.icon.clone())));
        let (name, icon) = found.unwrap_or_else(|| (id.clone(), None));
        view! { <Icon id=icon size=24/>" "<a href=Route::Condition(id).path() data-condition-link>{name}</a> }
    };
    let gear = state.with(|s| ds.with_value(|ds| s.equipment_conditions(ds)));
    let added = state.with(|s| s.payload.build.active_conditions.clone());
    let inflicted = state.with(|s| ds.with_value(|ds| s.inflicted_conditions(ds)));
    let in_effect = (!gear.is_empty() || !added.is_empty()).then(|| {
        view! {
            <div data-player-conditions>
                <h3>"Conditions in effect"</h3>
                <ul class="calc-stats">
                    {gear.into_iter().map(|(id, m)| view! { <li data-player-condition=id.clone()>{chip(id.clone())}{format!("{} (equipment)", with_mag(shown(&id, m)))}</li> }).collect_view()}
                    {added.into_iter().map(|c| view! { <li data-player-condition=c.condition_id.clone()>{chip(c.condition_id.clone())}{format!("{} (added)", with_mag(shown(&c.condition_id, c.magnitude)))}</li> }).collect_view()}
                </ul>
            </div>
        }
    });
    let inflicts = (!inflicted.is_empty()).then(|| {
        let line = move |c: &dhayavar_game_logic::calc_state::InflictedCondition| {
            let target = if c.on_enemy { "the enemy" } else { "you" };
            let duration = if c.duration > 0 { format!(" for {} rounds", c.duration) } else { String::new() };
            format!("{} on {target}{duration}, {}% chance {} ({})", with_mag(shown(&c.condition_id, f64::from(c.magnitude))), c.chance, c.when, c.source)
        };
        view! {
            <div data-inflicted-conditions>
                <h3>"Conditions you can cause"</h3>
                <ul class="calc-stats">
                    {inflicted.into_iter().map(|c| { let text = line(&c); view! { <li data-inflicted-condition=c.condition_id.clone()>{chip(c.condition_id.clone())}{text}</li> } }).collect_view()}
                </ul>
            </div>
        }
    });
    view! { {in_effect}{inflicts} }
}

/// A magnitude as a suffix: " ×2" or " immune", or nothing when the condition has none to show.
fn with_mag(text: String) -> String {
    if text.is_empty() { String::new() } else { format!(" {text}") }
}
