//! The Calculator page: a build against a monster, with the result pinned
//! beside it. The whole state lives in the address (`?b=`, see
//! `dhayavar_game_logic::calc_state`), written with replace-state so editing
//! does not fill the browser history.

pub mod build_tab;
pub mod conditions;
pub mod equipment;
pub mod level;
pub mod notices;
pub mod opponent;
pub mod results;
pub mod share;
pub mod skills;

use crate::pages::common::with_data;
use crate::router::use_router;
use build_tab::BuildTab;
use dhayavar_game_logic::calc_state::CalcState;
use dhayavar_game_logic::combat::adapter::Library;
use dhayavar_model::Dataset;
use leptos::prelude::*;
use notices::Notices;
use results::ResultsCard;
use std::rc::Rc;

#[component]
pub fn CalculatorPage() -> impl IntoView {
    view! {
        <article class="page-wide" data-calculator>
            <h1>"Calculator"</h1>
            {with_data(|ds| view! { <Calculator ds/> }.into_any())}
        </article>
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Build,
    Optimizer,
}

#[component]
fn Calculator(ds: Rc<Dataset>) -> impl IntoView {
    let router = use_router();
    let state = RwSignal::new(CalcState::from_query(&untrack(|| router.search()), &ds));
    let ds = StoredValue::new_local(ds);
    let lib = StoredValue::new_local(Rc::new(ds.with_value(|ds| Library::from_dataset(ds))));
    let tab = RwSignal::new(Tab::Build);

    // The address follows the state; the first run keeps the address as it was opened.
    Effect::new(move |previous: Option<()>| {
        let query = state.with(|s| s.to_query());
        if previous.is_some() {
            router.replace(&format!("/calculator/{query}"));
        }
    });

    let tab_button = move |which: Tab, id: &'static str, label: &'static str| {
        view! {
            <button type="button" data-tab=id aria-pressed=move || (tab.get() == which).to_string() on:click=move |_| tab.set(which)>
                {label}
            </button>
        }
    };
    view! {
        <div class="calc-tabs" role="group" aria-label="Calculator tab">
            {tab_button(Tab::Build, "build", "Build")}
            {tab_button(Tab::Optimizer, "optimizer", "Optimizer")}
        </div>
        <Notices state/>
        {move || match tab.get() {
            Tab::Build => view! {
                <div class="calc">
                    <BuildTab state ds=ds.get_value() lib=lib.get_value()/>
                    <ResultsCard state ds=ds.get_value() lib=lib.get_value()/>
                </div>
            }
            .into_any(),
            Tab::Optimizer => view! { <p class="status" data-optimizer-placeholder>"The optimizer is coming soon."</p> }.into_any(),
        }}
    }
}
