//! The Build tab's cards, left of the Results card.

use super::equipment::EquipmentCard;
use super::opponent::OpponentCard;
use dhayavar_game_logic::calc_state::CalcState;
use dhayavar_game_logic::combat::adapter::Library;
use dhayavar_model::Dataset;
use leptos::prelude::*;
use std::rc::Rc;

#[component]
pub fn BuildTab(state: RwSignal<CalcState>, ds: Rc<Dataset>, lib: Rc<Library>) -> impl IntoView {
    let _ = lib;
    view! {
        <div class="calc-build">
            <EquipmentCard state ds=ds.clone()/>
            <OpponentCard state ds/>
        </div>
    }
}
