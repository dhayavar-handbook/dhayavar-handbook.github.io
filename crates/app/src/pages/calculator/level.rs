//! The level card: the character level and where the level-up points go.

use dhayavar_game_logic::calc_state::{CalcState, LevelUpStat, MAX_LEVEL};
use dhayavar_model::Dataset;
use leptos::prelude::*;
use std::rc::Rc;

const STATS: [(LevelUpStat, &str, &str); 4] = [
    (LevelUpStat::Health, "health", "+5 Max HP"),
    (LevelUpStat::AttackChance, "attack-chance", "+5 Attack chance"),
    (LevelUpStat::AttackDamage, "attack-damage", "+1/+1 Attack damage"),
    (LevelUpStat::BlockChance, "block-chance", "+3 Block chance"),
];

fn points(s: &CalcState, stat: LevelUpStat) -> u32 {
    let c = &s.payload.build.level_up_choices;
    match stat {
        LevelUpStat::Health => c.health,
        LevelUpStat::AttackChance => c.attack_chance,
        LevelUpStat::AttackDamage => c.attack_damage,
        LevelUpStat::BlockChance => c.block_chance,
    }
}

#[component]
pub fn LevelCard(state: RwSignal<CalcState>, ds: Rc<Dataset>) -> impl IntoView {
    let ds = StoredValue::new_local(ds);
    let level = move || state.with(|s| s.payload.build.level);
    let left = move || state.with(|s| s.level_up_points_left());
    let rows = STATS
        .into_iter()
        .map(|(stat, key, label)| {
            let value = move || state.with(|s| points(s, stat));
            view! {
                <li data-levelup=key>
                    <span class="calc-row-label">{label}</span>
                    <button type="button" data-levelup-minus aria-label=format!("Fewer points in {label}") disabled=move || value() == 0
                        on:click=move |_| state.update(|s| { let v = points(s, stat); s.set_level_up_choice(stat, v.saturating_sub(1)) })>"−"</button>
                    <span class="calc-count" data-levelup-value>{value}</span>
                    <button type="button" data-levelup-plus aria-label=format!("More points in {label}") disabled=move || left() == 0
                        on:click=move |_| state.update(|s| { let v = points(s, stat); s.set_level_up_choice(stat, v + 1) })>"+"</button>
                </li>
            }
        })
        .collect_view();
    view! {
        <section class="card calc-level" data-level-card>
            <h2>"Level"</h2>
            <label>"Character level "
                <input type="number" min="1" max=MAX_LEVEL data-level prop:value=move || level().to_string()
                    on:change=move |e| {
                        if let Ok(n) = event_target_value(&e).trim().parse::<u32>() {
                            state.update(|s| ds.with_value(|ds| s.set_level(n, ds)));
                        }
                    }/>
            </label>
            <p>"Level-up points left: "<strong data-points-left="level-up">{left}</strong></p>
            <ul class="calc-rows">{rows}</ul>
        </section>
    }
}
