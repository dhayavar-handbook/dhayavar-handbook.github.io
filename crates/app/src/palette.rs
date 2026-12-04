//! Global search palette: Ctrl/Cmd+K from any page.

use crate::data::use_dataset;
use crate::listen::on_window;
use crate::router::use_router;
use dhayavar_game_logic::routes::Route;
use dhayavar_model::{Dataset, EntityKind, Hit};
use leptos::ev;
use leptos::prelude::*;

/// How many hits the palette lists.
const MAX_HITS: usize = 8;

/// Whether the palette is open; shared so the nav's search button can open it.
#[derive(Clone, Copy)]
pub struct PaletteState(pub RwSignal<bool>);

/// The page a search hit leads to, or `None` if the hit no longer points at
/// an entity of the dataset.
pub fn hit_route(ds: &Dataset, hit: &Hit) -> Option<Route> {
    let i = hit.idx as usize;
    Some(match hit.kind {
        EntityKind::Item => Route::Item(ds.items.get(i)?.id.clone()),
        EntityKind::Monster => Route::Monster(ds.actors.get(i)?.id.clone()),
        EntityKind::Npc => Route::Npc(ds.actors.get(i)?.id.clone()),
        EntityKind::Condition => Route::Condition(ds.conditions.get(i)?.id.clone()),
        EntityKind::Quest => Route::Quest(ds.quests.get(i)?.id.clone()),
        EntityKind::Map => Route::Map(ds.maps.get(i)?.id.clone()),
    })
}

fn kind_label(kind: EntityKind) -> &'static str {
    match kind {
        EntityKind::Item => "ITEM",
        EntityKind::Monster => "MONSTER",
        EntityKind::Npc => "NPC",
        EntityKind::Condition => "CONDITION",
        EntityKind::Quest => "QUEST",
        EntityKind::Map => "MAP",
    }
}

/// The palette's state, provided to the nav and the palette itself.
pub fn provide_palette_state() -> PaletteState {
    let state = PaletteState(RwSignal::new(false));
    provide_context(state);
    state
}

/// The palette dialog. Renders nothing while closed.
#[component]
pub fn Palette() -> impl IntoView {
    let PaletteState(open) = expect_context::<PaletteState>();
    let router = use_router();
    let dataset = use_dataset();
    let query = RwSignal::new(String::new());
    let selected = RwSignal::new(0usize);
    let input = NodeRef::<leptos::html::Input>::new();

    // (hit, where it leads) for the current query; empty until data is loaded.
    let results = Memo::new(move |_| -> Vec<(Hit, Route)> {
        let Some(Ok(ds)) = dataset.get() else {
            return Vec::new();
        };
        ds.search
            .query(&query.get(), MAX_HITS)
            .into_iter()
            .filter_map(|h| hit_route(&ds, &h).map(|r| (h, r)))
            .collect()
    });

    let close = move || {
        open.set(false);
        query.set(String::new());
        selected.set(0);
    };

    // Ctrl/Cmd+K toggles; Escape closes. Ignored while the spoiler gate is up.
    on_window(ev::keydown, move |event| {
        let k = event.key();
        if (event.ctrl_key() || event.meta_key()) && k.eq_ignore_ascii_case("k") {
            if document()
                .query_selector("[data-spoiler-gate]")
                .ok()
                .flatten()
                .is_some()
            {
                return;
            }
            event.prevent_default();
            if open.get_untracked() {
                close();
            } else {
                open.set(true);
            }
        } else if k == "Escape" && open.get_untracked() {
            close();
        }
    });

    // Focus the search box whenever the palette opens.
    Effect::new(move |_| {
        if let Some(i) = input.get() {
            let _ = i.focus();
        }
    });

    let go = move |route: Route| {
        close();
        router.navigate(&route.path());
    };

    let on_key = move |event: web_sys::KeyboardEvent| {
        let n = results.with(Vec::len);
        match event.key().as_str() {
            "ArrowDown" if n > 0 => {
                event.prevent_default();
                selected.update(|s| *s = (*s + 1) % n);
            }
            "ArrowUp" if n > 0 => {
                event.prevent_default();
                selected.update(|s| *s = (*s + n - 1) % n);
            }
            "Enter" => {
                event.prevent_default();
                let target = results.with(|r| {
                    r.get(selected.get_untracked())
                        .map(|(_, route)| route.clone())
                });
                if let Some(route) = target {
                    go(route);
                }
            }
            // The search box is the only tab stop in the dialog.
            "Tab" => event.prevent_default(),
            _ => {}
        }
    };

    let status = move || match dataset.get() {
        None => Some("Loading the game data…".to_string()),
        Some(Err(e)) => Some(format!("The game data could not be loaded: {e}")),
        Some(Ok(_)) if query.with(|q| q.trim().is_empty()) => Some(
            "Type a name to search items, monsters, NPCs, quests, conditions and maps.".to_string(),
        ),
        Some(Ok(_)) if results.with(Vec::is_empty) => Some("Nothing matches.".to_string()),
        Some(Ok(_)) => None,
    };

    let options = move || {
        results
            .get()
            .into_iter()
            .enumerate()
            .map(|(i, (hit, route))| {
                let is_selected = move || selected.get() == i;
                view! {
                    <li role="option" class:selected=is_selected aria-selected=move || is_selected().to_string()>
                        <a href=route.path() tabindex="-1" on:click=move |_| close()>
                            <span class="kind">{kind_label(hit.kind)}</span>
                            <span class="name">{hit.name}</span>
                        </a>
                    </li>
                }
            })
            .collect_view()
    };

    view! {
        <Show when=move || open.get()>
            <div class="palette-backdrop" data-palette on:click=move |_| close()>
                <div
                    class="palette"
                    role="dialog"
                    aria-modal="true"
                    aria-label="Search"
                    on:click=|event| event.stop_propagation()
                >
                    <input
                        node_ref=input
                        class="palette-input"
                        type="search"
                        placeholder="Search everything…"
                        autocomplete="off"
                        spellcheck="false"
                        aria-label="Search everything"
                        prop:value=move || query.get()
                        on:input=move |event| {
                            query.set(event_target_value(&event));
                            selected.set(0);
                        }
                        on:keydown=on_key
                    />
                    <ul class="palette-list" role="listbox">
                        {options}
                    </ul>
                    {move || status().map(|s| view! { <p class="palette-status">{s}</p> })}
                </div>
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dhayavar_model::{Actor, ActorEffects, EffectSet, Item};

    fn hit(kind: EntityKind, idx: u32) -> Hit {
        Hit {
            kind,
            idx,
            name: "x".into(),
        }
    }

    fn item(id: &str) -> Item {
        Item {
            id: id.into(),
            name: id.into(),
            icon: None,
            description: String::new(),
            category: String::new(),
            base_price: 0,
            is_weapon: false,
            display_type: String::new(),
            has_manual_price: false,
            effects: EffectSet::default(),
            dropped_by: vec![],
            sold_by: vec![],
            given_by_quests: vec![],
        }
    }

    #[test]
    fn item_hits_lead_to_the_item_page() {
        let mut ds = Dataset::default();
        ds.items.push(item("iron_sword"));
        assert_eq!(
            hit_route(&ds, &hit(EntityKind::Item, 0)),
            Some(Route::Item("iron_sword".into()))
        );
    }

    #[test]
    fn a_stale_index_is_no_route_instead_of_a_panic() {
        let ds = Dataset::default();
        for kind in [
            EntityKind::Item,
            EntityKind::Monster,
            EntityKind::Npc,
            EntityKind::Condition,
            EntityKind::Quest,
            EntityKind::Map,
        ] {
            assert_eq!(hit_route(&ds, &hit(kind, 3)), None, "{kind:?}");
        }
    }

    #[test]
    fn monster_and_npc_hits_share_actors_but_keep_their_own_page() {
        let mut ds = Dataset::default();
        ds.actors.push(actor("wolf"));
        assert_eq!(
            hit_route(&ds, &hit(EntityKind::Monster, 0)),
            Some(Route::Monster("wolf".into()))
        );
        assert_eq!(
            hit_route(&ds, &hit(EntityKind::Npc, 0)),
            Some(Route::Npc("wolf".into()))
        );
    }

    fn actor(id: &str) -> Actor {
        Actor {
            id: id.into(),
            name: id.into(),
            icon: None,
            max_hp: 10,
            max_ap: 10,
            attack_chance: 50,
            attack_cost: 10,
            damage_min: 1,
            damage_max: 2,
            block_chance: 0,
            damage_resistance: 0,
            critical_chance: 0,
            critical_multiplier: 1.0,
            move_cost: 10,
            exp: 0,
            unique: false,
            faction: String::new(),
            monster_class: String::new(),
            effects: ActorEffects::default(),
            droplist: None,
            shop: vec![],
            locations: vec![],
            quests: vec![],
            can_turn_hostile: vec![],
            friendly: false,
        }
    }
}
