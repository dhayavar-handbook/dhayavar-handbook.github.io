//! The Build tab's cards, left of the Results card.

use super::conditions::ConditionsCard;
use super::equipment::EquipmentCard;
use super::level::LevelCard;
use super::opponent::OpponentCard;
use super::share::ShareCard;
use super::skills::SkillsCard;
use dhayavar_game_logic::calc_state::CalcState;
use dhayavar_game_logic::combat::adapter::Library;
use dhayavar_model::Dataset;
use leptos::prelude::*;
use std::rc::Rc;

#[component]
pub fn BuildTab(state: RwSignal<CalcState>, ds: Rc<Dataset>, lib: Rc<Library>) -> impl IntoView {
    view! {
        <div class="calc-build">
            <LevelCard state ds=ds.clone()/>
            <EquipmentCard state ds=ds.clone()/>
            <SkillsCard state ds=ds.clone() lib/>
            <ConditionsCard state ds=ds.clone()/>
            <OpponentCard state ds=ds.clone()/>
            <ShareCard state ds/>
        </div>
    }
}
