//! The Results card, pinned beside the build.

use dhayavar_game_logic::calc_state::{CalcResults, CalcState};
use dhayavar_game_logic::combat::adapter::Library;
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
    view! {
        <aside class="card calc-results" data-results-card>
            <h2>"Results"</h2>
            {body}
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
    let st = &r.stats;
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
        <div data-results>
            <p class="calc-difficulty" style=format!("color:{}", difficulty_color(s.difficulty_label))>{format!("Difficulty: {} ({})", s.difficulty_label, s.difficulty)}</p>
            <p>"Damage per turn: "<span data-result="damage-per-turn">{format!("{:.2}", s.damage_per_turn)}</span></p>
            <p>"Turns to kill: "<span data-result="turns-to-kill">{turns_text(r.turns_to_kill)}</span></p>
            <p>"HP change per turn: "<span data-result="hp-per-turn" style=format!("color:{}", per_turn.1)>{per_turn.0}</span></p>
            <p>"HP change per kill: "<span data-result="hp-per-kill" style=format!("color:{}", per_kill.1)>{per_kill.0}</span></p>
            <h3>"Player stats"</h3>
            <ul class="calc-stats" data-player-stats>
                <li>{format!("Damage potential: {}-{}", st.damage_potential.min, st.damage_potential.max)}</li>
                {rows.into_iter().map(|(label, v)| view! { <li>{format!("{label}: {v}")}</li> }).collect_view()}
            </ul>
        </div>
    }
}
