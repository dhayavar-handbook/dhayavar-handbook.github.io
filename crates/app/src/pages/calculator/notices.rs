//! What loading a link or changing the level took out of the build, in words.

use dhayavar_game_logic::build_rules::Reset;
use dhayavar_game_logic::calc_state::{CalcState, Notice};
use dhayavar_game_logic::codec::{CodecError, RefKind};
use leptos::prelude::*;

pub fn notice_text(n: &Notice) -> String {
    match n {
        Notice::Reset(Reset::LevelUpChoices) => "Your level-up points were cleared: you had spent more than your level gives.".to_string(),
        Notice::Reset(Reset::Skills) => "Your skill points were cleared: you had spent more than your level gives.".to_string(),
        Notice::Reset(Reset::FortitudePoints { removed }) => {
            format!("{removed} fortitude point{} removed: the level is too low for {}.", if *removed == 1 { " was" } else { "s were" }, if *removed == 1 { "it" } else { "them" })
        }
        Notice::Reset(Reset::Proficiencies { removed }) => format!("These proficiencies were removed: only a quest reward can start one, and none is ticked: {}.", removed.join(", ")),
        Notice::Reset(Reset::FortitudeLevels) => "Some fortitude points were moved to levels they allow.".to_string(),
        Notice::Dropped(d) => {
            let what = match d.kind {
                RefKind::Item => "item",
                RefKind::Monster => "monster",
                RefKind::Condition => "condition",
                RefKind::Skill => "skill",
                RefKind::SkillGrant => "quest reward",
            };
            format!("The {what} \"{}\" is no longer in the game data and was left out ({}).", d.id, d.place)
        }
        Notice::BadLink(CodecError::NotBase64 | CodecError::NotJson) => "That build code could not be read, so you are starting from an empty build.".to_string(),
        Notice::BadLink(CodecError::Empty) => "There was no build code to read.".to_string(),
    }
}

#[component]
pub fn Notices(state: RwSignal<CalcState>) -> impl IntoView {
    move || {
        let notes = state.with(|s| s.notices.iter().map(notice_text).collect::<Vec<_>>());
        (!notes.is_empty()).then(|| {
            view! { <ul class="calc-notices" data-notices role="status">{notes.into_iter().map(|n| view! { <li data-notice>{n}</li> }).collect_view()}</ul> }
        })
    }
}
