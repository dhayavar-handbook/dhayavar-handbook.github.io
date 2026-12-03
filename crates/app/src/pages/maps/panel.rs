//! The "Separate maps" panel: the Overworld on top, then each area. Areas
//! with several levels (Undertell, Ratdom, ...) show one tab per level.

use dhayavar_model::MapGroup;
use leptos::prelude::*;

/// Which segment the global map shows: (group, level) indices into
/// `Dataset::groups`.
pub type Selection = RwSignal<(usize, usize)>;

#[component]
pub fn Panel(groups: Vec<MapGroup>, selection: Selection) -> impl IntoView {
    let entries = groups
        .into_iter()
        .enumerate()
        .map(|(g, group)| {
            let single = group.levels.len() <= 1;
            let buttons = group
                .levels
                .iter()
                .enumerate()
                .map(|(l, level)| {
                    let label = if single { group.name.clone() } else { level.label.clone() };
                    let pressed = move || (selection.get() == (g, l)).to_string();
                    view! {
                        <button type="button" data-level aria-pressed=pressed on:click=move |_| selection.set((g, l))>
                            {label}
                        </button>
                    }
                })
                .collect_view();
            let name = (!single).then(|| view! { <p class="panel-name">{group.name.clone()}</p> });
            view! {
                <div class="panel-group" data-group=group.name.clone()>
                    {name}
                    <div class="panel-levels">{buttons}</div>
                </div>
            }
        })
        .collect_view();
    view! {
        <nav class="panel" data-panel aria-label="Separate maps">
            <h2>"Separate maps"</h2>
            {entries}
        </nav>
    }
}
