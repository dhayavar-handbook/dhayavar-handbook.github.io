//! The equipment card: nine slots with item icons; a slot opens a searchable list of what fits it.

use crate::icon::Icon;
use dhayavar_game_logic::calc_state::CalcState;
use dhayavar_game_logic::codec::SLOTS;
use dhayavar_model::{Dataset, Item};
use leptos::prelude::*;
use std::rc::Rc;

fn slot_label(slot: &str) -> &'static str {
    match slot {
        "weapon" => "Weapon",
        "shield" => "Off hand",
        "head" => "Head",
        "body" => "Body",
        "hand" => "Hands",
        "feet" => "Feet",
        "neck" => "Neck",
        "leftring" => "Left ring",
        "rightring" => "Right ring",
        _ => "Slot",
    }
}

const LIST_LIMIT: usize = 40;

#[component]
pub fn EquipmentCard(state: RwSignal<CalcState>, ds: Rc<Dataset>) -> impl IntoView {
    let ds = StoredValue::new_local(ds);
    let open = RwSignal::new(None::<&'static str>);
    let query = RwSignal::new(String::new());

    let slots = SLOTS
        .iter()
        .map(|&slot| {
            let item = move || {
                let id = state.with(|s| s.payload.build.equipment.get(slot).cloned())?;
                ds.with_value(|ds| ds.items.iter().find(|i| i.id == id).cloned())
            };
            view! {
                <button type="button" class="calc-slot" data-slot=slot aria-expanded=move || (open.get() == Some(slot)).to_string()
                    disabled=move || state.with(|s| ds.with_value(|ds| s.slot_blocked(ds, slot)))
                    title=move || state.with(|s| ds.with_value(|ds| s.slot_blocked(ds, slot))).then_some("A two-handed weapon fills both hands")
                    on:click=move |_| {
                        query.set(String::new());
                        open.update(|o| *o = if *o == Some(slot) { None } else { Some(slot) });
                    }>
                    <span class="calc-slot-label">{slot_label(slot)}</span>
                    {move || {
                        let it = item();
                        view! {
                            <Icon id=it.as_ref().and_then(|i| i.icon.clone()) size=32/>
                            <span class="calc-slot-item" data-slot-item>{it.map(|i| i.name).unwrap_or_else(|| "Empty".to_string())}</span>
                        }
                    }}
                </button>
            }
        })
        .collect_view();

    let picker = move || {
        let slot = open.get()?;
        let q = query.get().trim().to_lowercase();
        let mut fits: Vec<Item> = ds.with_value(|ds| {
            ds.items
                .iter()
                .filter(|i| CalcState::slot_accepts(ds, slot, i) && (q.is_empty() || i.name.to_lowercase().contains(&q)))
                .cloned()
                .collect()
        });
        fits.sort_by(|a, b| a.name.cmp(&b.name));
        let more = fits.len().saturating_sub(LIST_LIMIT);
        fits.truncate(LIST_LIMIT);
        let choose = move |id: Option<String>| {
            state.update(|s| ds.with_value(|ds| s.equip(slot, id.as_deref(), ds)));
            open.set(None);
        };
        Some(view! {
            <div class="calc-picker" data-slot-picker=slot>
                <input type="search" data-slot-search placeholder=format!("Find {}…", slot_label(slot).to_lowercase()) autocomplete="off" spellcheck="false"
                    prop:value=move || query.get() on:input=move |e| query.set(event_target_value(&e))/>
                <ul>
                    <li><button type="button" class="btn-link" data-slot-choice="" on:click=move |_| choose(None)>"Empty"</button></li>
                    {fits
                        .into_iter()
                        .map(|i| {
                            let id = i.id.clone();
                            view! {
                                <li>
                                    <button type="button" class="btn-link" data-slot-choice=i.id.clone() on:click=move |_| choose(Some(id.clone()))>
                                        <Icon id=i.icon.clone() size=24/>" "{i.name.clone()}
                                    </button>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
                {(more > 0).then(|| view! { <p class="status">{format!("{more} more: type to narrow the list.")}</p> })}
            </div>
        })
    };

    view! {
        <section class="card calc-equipment" data-equipment>
            <h2>"Equipment"</h2>
            <div class="calc-slots">{slots}</div>
            {picker}
        </section>
    }
}
