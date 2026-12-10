//! Pages. Only Credits and the not-found page are real so far; the other
//! routes show a placeholder until their tasks build them.

pub mod calculator;
pub mod common;
pub mod conditions;
pub mod credits;
pub mod home;
pub mod maps;
pub mod items;
pub mod monsters;
pub mod npcs;
pub mod quests;
pub mod wayfinder;

use crate::router::use_router;
use dhayavar_game_logic::routes::Route;
use leptos::prelude::*;

/// The page for the current location.
///
/// The page is chosen by *section*: `/items` and `/items/iron_sword` are the
/// same page (a list with an optional detail), so moving between them keeps
/// it mounted. A list page reads the id from the router itself.
#[component]
pub fn Pages() -> impl IntoView {
    let router = use_router();
    let section = Memo::new(move |_| router.route().map(|r| r.list()));
    move || match section.get() {
        Some(Route::Credits) => credits::CreditsPage().into_any(),
        Some(Route::Home) => home::HomePage().into_any(),
        Some(Route::Items) => items::ItemsPage().into_any(),
        Some(Route::Monsters) => monsters::MonstersPage().into_any(),
        Some(Route::Npcs) => npcs::NpcsPage().into_any(),
        Some(Route::Conditions) => conditions::ConditionsPage().into_any(),
        Some(Route::Quests) => quests::QuestsPage().into_any(),
        Some(Route::Maps) => maps::MapsPage().into_any(),
        Some(Route::Calculator) => calculator::CalculatorPage().into_any(),
        Some(Route::Wayfinder) => wayfinder::WayfinderPage().into_any(),
        Some(route) => view! { <Placeholder route/> }.into_any(),
        None => view! { <NotFound/> }.into_any(),
    }
}

fn title_of(route: &Route) -> &'static str {
    match route {
        Route::Home => "Home",
        Route::Items | Route::Item(_) => "Items",
        Route::Monsters | Route::Monster(_) => "Monsters",
        Route::Npcs | Route::Npc(_) => "NPCs",
        Route::Conditions | Route::Condition(_) => "Conditions",
        Route::Quests | Route::Quest(_) => "Quests",
        Route::Maps | Route::Map(_) => "Maps",
        Route::Calculator => "Calculator",
        Route::Wayfinder => "Wayfinder",
        Route::Credits => "Credits",
    }
}

#[component]
fn Placeholder(route: Route) -> impl IntoView {
    view! {
        <article class="page">
            <h1>{title_of(&route)}</h1>
            <p>"This page is not built yet."</p>
        </article>
    }
}

#[component]
fn NotFound() -> impl IntoView {
    view! {
        <article class="page">
            <h1>"Page not found"</h1>
            <p>"There is nothing at this address. " <a href=Route::Home.path()>"Back to the start page"</a></p>
        </article>
    }
}
