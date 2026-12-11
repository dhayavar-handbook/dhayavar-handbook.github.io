//! Page titles, descriptions and canonical URLs.
//!
//! Shared by the build tool (which writes them into every prerendered page)
//! and the app (which updates the head on in-app navigation), so a page has
//! the same title whether it was loaded or navigated to.
//!
//! Quest descriptions never contain log text: a search snippet must not
//! spoil the story.

use crate::routes::Route;
use crate::site::SITE_NAME;
use dhayavar_model::{ActorKind, Dataset};

/// Longest meta description, in characters.
pub const MAX_DESCRIPTION: usize = 160;

/// What the head of a page says about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meta {
    pub title: String,
    pub description: String,
    /// Pages that must stay out of search results.
    pub noindex: bool,
}

/// The absolute canonical URL of `route` on `site_url` (no trailing slash in
/// `site_url`). Pages are served as `<path>/index.html`, which GitHub Pages
/// reaches through a redirect to the path with a trailing slash, so that
/// form is the canonical one; there is never a query string.
pub fn canonical_url(site_url: &str, route: &Route) -> String {
    let site = site_url.trim_end_matches('/');
    match route {
        Route::Home => format!("{site}/"),
        other => format!("{site}{}", other.path()),
    }
}

/// `text` cut to at most [`MAX_DESCRIPTION`] characters at a word boundary,
/// with `…` when something was cut. Whitespace runs collapse to one space.
pub fn clip(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= MAX_DESCRIPTION {
        return flat;
    }
    let cut: String = flat.chars().take(MAX_DESCRIPTION - 1).collect();
    let cut = match cut.rfind(' ') {
        Some(i) if i > MAX_DESCRIPTION / 2 => cut[..i].to_string(),
        _ => cut,
    };
    format!("{}…", cut.trim_end_matches([' ', ',', ';', ':', '.', '-']))
}

fn section(route: &Route) -> &'static str {
    match route.list() {
        Route::Items => "Items",
        Route::Monsters => "Monsters",
        Route::Npcs => "NPCs",
        Route::Conditions => "Conditions",
        Route::Quests => "Quests",
        Route::Maps => "Maps",
        Route::Calculator => "Calculator",
        Route::Wayfinder => "Wayfinder",
        Route::Credits => "Credits",
        _ => "",
    }
}

/// Title of a page, `<name> · <section> · Dhayavar Handbook`.
fn title(name: &str, route: &Route) -> String {
    format!("{name} · {} · {SITE_NAME}", section(route))
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn is_shared(name: &str, shared: usize) -> bool {
    shared > 1 && !name.is_empty()
}

fn list_meta(name: &str, description: String) -> Meta {
    let heading = match name {
        "Items" => "Andor's Trail items database",
        "Monsters" => "Andor's Trail monster guide",
        "NPCs" => "Andor's Trail NPCs and characters",
        "Conditions" => "Andor's Trail conditions guide",
        "Quests" => "Andor's Trail quest guide",
        "Maps" => "Andor's Trail maps and world map",
        other => other,
    };
    Meta { title: format!("{heading} · {SITE_NAME}"), description: clip(&description), noindex: false }
}

/// A detail page. When another page of the same kind has the same name the
/// id goes into the title, so no two pages share one.
fn detail_meta(route: &Route, name: &str, same_name: usize, description: String) -> Meta {
    let shown = match route.id() {
        Some(id) if is_shared(name, same_name) => format!("{name} ({id})"),
        _ => name.to_string(),
    };
    Meta { title: title(&shown, route), description: clip(&description), noindex: false }
}

/// Meta for `route`, or `None` when the entity does not exist (the page is
/// then a not-found page and gets no meta).
pub fn meta_for(route: &Route, ds: &Dataset) -> Option<Meta> {
    let monsters = || ds.actors.iter().filter(|a| a.kind() == ActorKind::Monster);
    let people = || ds.actors.iter().filter(|a| a.is_person());
    Some(match route {
        Route::Home => Meta {
            title: format!("{SITE_NAME} · Andor's Trail guide, database and maps"),
            description: clip(&format!(
                "Unofficial Andor's Trail guide and database: {} items, {} monsters, quests, conditions and {} maps with drops and shops, plus a Wayfinder route planner.",
                ds.items.len(),
                ds.actors.iter().filter(|a| !a.is_person()).count(),
                ds.maps.len()
            )),
            noindex: false,
        },
        Route::Items => list_meta("Items", format!("Andor's Trail items database: all {} items with stats, effects, prices, who sells them and which monsters drop them.", ds.items.len())),
        Route::Monsters => list_meta("Monsters", format!("Andor's Trail monster guide: all {} monsters with hit points, damage, experience, drops and where they live.", ds.actors.iter().filter(|a| !a.is_person()).count())),
        Route::Npcs => list_meta("NPCs", format!("Andor's Trail NPC guide: all {} characters with shops, quests they take part in and where to find them.", people().count())),
        Route::Conditions => list_meta("Conditions", format!("Andor's Trail conditions guide: all {} status conditions, what each does and which items, monsters and skills apply or cure it.", ds.conditions.len())),
        Route::Quests => list_meta("Quests", format!("Andor's Trail quest guide: all {} quests with stages, requirements and rewards, shown as branching graphs.", ds.quests.iter().filter(|q| q.show_in_log).count())),
        Route::Maps => list_meta("Maps", format!("Andor's Trail maps: the world map and all {} maps, with monsters, characters, exits and signs.", ds.maps.len())),
        Route::Credits => list_meta("Credits", "Credits and attribution for the Andor's Trail game, its art and the data this unofficial fan site is built from.".into()),
        Route::Calculator => Meta {
            title: format!("Andor's Trail build calculator: damage and fight simulator · {SITE_NAME}"),
            description: clip("Andor's Trail build calculator: set level, gear, skills and conditions, pick a monster and see its stats, damage per turn, turns to kill and HP lost per kill. Share a build as a link."),
            noindex: false,
        },
        Route::Wayfinder => Meta {
            title: format!("Wayfinder: Andor's Trail route planner · {SITE_NAME}"),
            description: clip("Andor's Trail route planner: pick any two tiles and get the shortest walk between them across maps, step by step, with a map of each leg. Block a step and it reroutes."),
            noindex: false,
        },
        Route::Item(id) => {
            let i = ds.items.iter().find(|i| &i.id == id)?;
            let category = ds.categories.iter().find(|c| c.id == i.category).map_or("item", |c| c.name.as_str());
            let mut d = format!("{}: {} in Andor's Trail", i.name, category.to_lowercase());
            if i.base_price > 0 {
                d.push_str(&format!(", base price {} gold", i.base_price));
            }
            d.push('.');
            if !i.description.trim().is_empty() {
                d.push(' ');
                d.push_str(i.description.trim());
            }
            detail_meta(route, &i.name, ds.items.iter().filter(|o| o.name == i.name).count(), d)
        }
        Route::Monster(id) => {
            let a = monsters().find(|a| &a.id == id)?;
            let d = format!(
                "{}: monster in Andor's Trail with {} HP, {}-{} damage and {} experience. Found on {}.",
                a.name,
                a.max_hp,
                a.damage_min,
                a.damage_max,
                a.exp,
                plural(a.locations.len(), "map", "maps")
            );
            detail_meta(route, &a.name, monsters().filter(|o| o.name == a.name).count(), d)
        }
        Route::Npc(id) => {
            let a = people().find(|a| &a.id == id)?;
            let mut d = format!("{}: character in Andor's Trail", a.name);
            if !a.shop.is_empty() {
                d.push_str(&format!(", sells {}", plural(a.shop.len(), "item", "items")));
            }
            if !a.locations.is_empty() {
                d.push_str(&format!(", found on {}", plural(a.locations.len(), "map", "maps")));
            }
            d.push('.');
            detail_meta(route, &a.name, people().filter(|o| o.name == a.name).count(), d)
        }
        Route::Condition(id) => {
            let c = ds.conditions.iter().find(|c| &c.id == id)?;
            let mut d = format!("{}: status condition in Andor's Trail.", c.name);
            if !c.description.trim().is_empty() {
                d.push(' ');
                d.push_str(c.description.trim());
            }
            detail_meta(route, &c.name, ds.conditions.iter().filter(|o| o.name == c.name).count(), d)
        }
        Route::Quest(id) => {
            let q = ds.quests.iter().find(|q| &q.id == id && q.show_in_log)?;
            let mut d = format!("{}: quest in Andor's Trail with {}", q.name, plural(q.stages.len(), "stage", "stages"));
            if let Some(a) = q.starts_with.and_then(|a| ds.actors.get(a.index())) {
                d.push_str(&format!(", started by {}", a.name));
            }
            d.push_str(". Stage requirements and rewards.");
            detail_meta(route, &q.name, ds.quests.iter().filter(|o| o.show_in_log && o.name == q.name).count(), d)
        }
        Route::Map(id) => {
            let m = ds.maps.iter().find(|m| &m.id == id)?;
            let d = format!(
                "Map of {} in Andor's Trail, {}x{} tiles: monsters and characters found here, exits to other maps, signs and containers.",
                m.name, m.width, m.height
            );
            detail_meta(route, &m.name, ds.maps.iter().filter(|o| o.name == m.name).count(), d)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_urls_are_absolute_with_a_trailing_slash_and_no_query() {
        assert_eq!(canonical_url("https://x.example", &Route::Home), "https://x.example/");
        assert_eq!(canonical_url("https://x.example/", &Route::Items), "https://x.example/items/");
        assert_eq!(canonical_url("https://x.example", &Route::Monster("wolf".into())), "https://x.example/monsters/wolf/");
    }

    #[test]
    fn clip_keeps_short_text_and_cuts_long_text_at_a_word() {
        assert_eq!(clip("  a   b\nc "), "a b c");
        let long = "word ".repeat(80);
        let c = clip(&long);
        assert!(c.chars().count() <= MAX_DESCRIPTION, "{}", c.chars().count());
        assert!(c.ends_with('…') && !c.contains("wor…"), "{c}");
        let no_spaces = "x".repeat(300);
        assert_eq!(clip(&no_spaces).chars().count(), MAX_DESCRIPTION);
    }
}
