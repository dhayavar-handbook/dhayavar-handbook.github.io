//! The skills card: skill levels (points cost one level each), fortitude's per-point levels, and the
//! quest rewards that raise a skill without costing a point, each an explicit choice.

use dhayavar_game_logic::calc_state::{CalcState, GrantChoice, SkillStats};
use dhayavar_game_logic::combat::adapter::Library;
use dhayavar_game_logic::skill_meta::{all_skills, SkillCategory, SkillMeta};
use dhayavar_model::Dataset;
use leptos::prelude::*;
use std::rc::Rc;
use wasm_bindgen::JsCast;

const GROUPS: [(SkillCategory, &str); 4] = [
    (SkillCategory::General, "General"),
    (SkillCategory::WeaponProficiency, "Weapon proficiencies"),
    (SkillCategory::ArmorProficiency, "Armor proficiencies"),
    (SkillCategory::Fightstyle, "Fighting styles"),
];

fn grant_label(g: &GrantChoice) -> String {
    if g.giver_names.is_empty() && !g.place_names.is_empty() {
        format!("Quest reward found on {}: a free level", g.place_names.join(" or "))
    } else if g.giver_names.is_empty() {
        "Quest reward (unknown source): a free level".to_string()
    } else {
        format!("Quest reward from {}: a free level", g.giver_names.join(" or "))
    }
}

#[component]
pub fn SkillsCard(state: RwSignal<CalcState>, ds: Rc<Dataset>, lib: Rc<Library>) -> impl IntoView {
    let ds = StoredValue::new_local(ds);
    let lib = StoredValue::new_local(lib);
    let message = RwSignal::new(None::<String>);
    let left = move || state.with(|s| ds.with_value(|ds| s.skill_points_left(ds)));
    // What the stat requirements (Corpse Eater, Bark Skin) read.
    let stats = move |s: &CalcState| {
        let st = lib.with_value(|lib| s.player_stats(lib));
        SkillStats { max_hp: Some(st.max_hp), block_chance: Some(st.block_chance) }
    };
    // What changing `skill` to `level` would say, without changing anything.
    let probe = move |skill: &'static str, level: u32| -> Result<(), String> {
        let mut s = state.get();
        let st = stats(&s);
        ds.with_value(|ds| s.set_skill_level(skill, level, ds, &st))
    };
    let set = move |skill: &'static str, level: u32| {
        state.update(|s| {
            let st = stats(s);
            message.set(ds.with_value(|ds| s.set_skill_level(skill, level, ds, &st)).err());
        });
    };

    let row = move |meta: &'static SkillMeta| {
        let id = meta.id;
        let level = move || state.with(|s| s.payload.build.skill_levels.get(id).copied().unwrap_or(0));
        let plus_why = move || probe(id, level() + 1).err();
        let minus_why = move || if level() == 0 { Some("Already at 0".to_string()) } else { probe(id, level() - 1).err() };
        let grants = move || state.with(|s| ds.with_value(|ds| s.grants_for(id, ds)));
        let fortitude = (id == "fortitude").then(|| {
            let points = move || state.with(|s| s.payload.build.fortitude_levels.clone());
            view! {
                <ul class="calc-fortitude" data-fortitude-points>
                    {move || points().into_iter().enumerate().map(|(i, at)| {
                        view! {
                            <li>"Point " {i + 1} " taken at level "
                                <input type="number" data-fortitude-point=i.to_string() prop:value=at.to_string()
                                    on:change=move |e| {
                                        if let Ok(n) = event_target_value(&e).trim().parse::<u32>() {
                                            state.update(|s| ds.with_value(|ds| s.set_fortitude_point_level(i, n, ds)));
                                        }
                                    }/>
                            </li>
                        }
                    }).collect_view()}
                </ul>
            }
        });
        view! {
            <li class="calc-skill" data-skill=id>
                <span class="calc-row-label">{meta.name}{meta.max_level.map(|m| format!(" (max {m})"))}</span>
                <button type="button" data-skill-minus aria-label=format!("Lower {}", meta.name) disabled=move || minus_why().is_some()
                    title=move || minus_why().unwrap_or_default() on:click=move |_| set(id, level().saturating_sub(1))>"−"</button>
                <span class="calc-count" data-skill-level>{level}</span>
                <button type="button" data-skill-plus aria-label=format!("Raise {}", meta.name) disabled=move || plus_why().is_some()
                    title=move || plus_why().unwrap_or_default() on:click=move |_| set(id, level() + 1)>"+"</button>
                {fortitude}
                {move || grants().into_iter().map(|g| {
                    let gid = g.id.clone();
                    let label = grant_label(&g);
                    let blocked = g.blocked && !g.ticked;
                    view! {
                        <label class="calc-grant">
                            <input type="checkbox" data-grant=g.id.clone() prop:checked=g.ticked disabled=blocked
                                title=blocked.then_some("You can take only one of these rewards: another one is already ticked")
                                on:change=move |e| {
                                    let on = event_target_checked(&e);
                                    let mut result = Ok(());
                                    state.update(|s| result = ds.with_value(|ds| s.set_grant(&gid, on, ds)));
                                    if let Err(why) = result {
                                        // The state did not change, so put the box back by hand.
                                        if let Some(input) = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                            input.set_checked(!on);
                                        }
                                        message.set(Some(why));
                                    } else {
                                        message.set(None);
                                    }
                                }/>
                            " " {label}
                        </label>
                    }
                }).collect_view()}
            </li>
        }
    };

    let groups = GROUPS
        .into_iter()
        .map(|(cat, title)| {
            let rows = all_skills().iter().filter(|m| m.category == cat).map(|m| row(m)).collect_view();
            view! { <h3>{title}</h3><ul class="calc-rows">{rows}</ul> }
        })
        .collect_view();
    view! {
        <section class="card calc-skills" data-skills-card>
            <h2>"Skills"</h2>
            <p>"Skill points left: "<strong data-points-left="skill">{left}</strong></p>
            {move || message.get().map(|m| view! { <p class="status-error" data-skill-message role="alert">{m}</p> })}
            {groups}
        </section>
    }
}
