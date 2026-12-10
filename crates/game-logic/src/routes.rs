//! Site routes: the single definition of which URL shows which page.
//!
//! Shared by the app (router, nav) and, later, the build tool (prerendered
//! pages, sitemap), so the two cannot disagree about a path.

/// A page of the site. Detail routes carry the entity's game id
/// (`/monsters/wolf`); drawer and full-page views share one route.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Route {
    Home,
    Items,
    Item(String),
    Monsters,
    Monster(String),
    Npcs,
    Npc(String),
    Conditions,
    Condition(String),
    Quests,
    Quest(String),
    Maps,
    Map(String),
    Calculator,
    Wayfinder,
    Credits,
}

/// Nav entries in the order the spec fixes: label and the list route.
/// Home is the brand link and Credits is reached from the footer, so
/// neither is listed here.
pub const NAV: [(&str, Route); 8] = [
    ("Items", Route::Items),
    ("Monsters", Route::Monsters),
    ("NPCs", Route::Npcs),
    ("Conditions", Route::Conditions),
    ("Quests", Route::Quests),
    ("Maps", Route::Maps),
    ("Calculator", Route::Calculator),
    ("Wayfinder", Route::Wayfinder),
];

impl Route {
    /// The canonical absolute path, starting with `/` and ending with `/`
    /// (the form the sitemap and canonical tags use, so links need no redirect).
    pub fn path(&self) -> String {
        match self {
            Route::Home => "/".into(),
            Route::Items => "/items/".into(),
            Route::Item(id) => format!("/items/{id}/"),
            Route::Monsters => "/monsters/".into(),
            Route::Monster(id) => format!("/monsters/{id}/"),
            Route::Npcs => "/npcs/".into(),
            Route::Npc(id) => format!("/npcs/{id}/"),
            Route::Conditions => "/conditions/".into(),
            Route::Condition(id) => format!("/conditions/{id}/"),
            Route::Quests => "/quests/".into(),
            Route::Quest(id) => format!("/quests/{id}/"),
            Route::Maps => "/maps/".into(),
            Route::Map(id) => format!("/maps/{id}/"),
            Route::Calculator => "/calculator/".into(),
            Route::Wayfinder => "/wayfinder/".into(),
            Route::Credits => "/credits/".into(),
        }
    }

    /// Parses a location path. A query string, a fragment and one trailing
    /// slash are ignored. Returns `None` for anything that is not a page
    /// (the app then shows its not-found page).
    pub fn parse(path: &str) -> Option<Route> {
        let path = path.split(['?', '#']).next().unwrap_or("");
        let path = if path.is_empty() { "/" } else { path };
        let rest = path.strip_prefix('/')?;
        let rest = rest.strip_suffix('/').unwrap_or(rest);
        if rest.is_empty() {
            return Some(Route::Home);
        }
        let mut parts = rest.split('/');
        let section = parts.next()?;
        let id = parts.next();
        if parts.next().is_some() {
            return None;
        }
        let id = match id {
            None => None,
            Some(s) if valid_id(s) => Some(s.to_string()),
            Some(_) => return None,
        };
        Some(match (section, id) {
            ("items", None) => Route::Items,
            ("items", Some(id)) => Route::Item(id),
            ("monsters", None) => Route::Monsters,
            ("monsters", Some(id)) => Route::Monster(id),
            ("npcs", None) => Route::Npcs,
            ("npcs", Some(id)) => Route::Npc(id),
            ("conditions", None) => Route::Conditions,
            ("conditions", Some(id)) => Route::Condition(id),
            ("quests", None) => Route::Quests,
            ("quests", Some(id)) => Route::Quest(id),
            ("maps", None) => Route::Maps,
            ("maps", Some(id)) => Route::Map(id),
            ("calculator", None) => Route::Calculator,
            ("wayfinder", None) => Route::Wayfinder,
            ("credits", None) => Route::Credits,
            _ => return None,
        })
    }

    /// The entity id of a detail route (`wolf` for `/monsters/wolf`).
    pub fn id(&self) -> Option<&str> {
        match self {
            Route::Item(id)
            | Route::Monster(id)
            | Route::Npc(id)
            | Route::Condition(id)
            | Route::Quest(id)
            | Route::Map(id) => Some(id),
            _ => None,
        }
    }

    /// The list page a detail route belongs to; any other route is its own list.
    pub fn list(&self) -> Route {
        match self {
            Route::Item(_) => Route::Items,
            Route::Monster(_) => Route::Monsters,
            Route::Npc(_) => Route::Npcs,
            Route::Condition(_) => Route::Conditions,
            Route::Quest(_) => Route::Quests,
            Route::Map(_) => Route::Maps,
            other => other.clone(),
        }
    }

    /// The detail route for entity `id` of this list page, or `None` when
    /// this is not a list page that has detail pages.
    pub fn detail(&self, id: &str) -> Option<Route> {
        let id = id.to_string();
        Some(match self {
            Route::Items => Route::Item(id),
            Route::Monsters => Route::Monster(id),
            Route::Npcs => Route::Npc(id),
            Route::Conditions => Route::Condition(id),
            Route::Quests => Route::Quest(id),
            Route::Maps => Route::Map(id),
            _ => return None,
        })
    }

    /// Where a retired path now lives (`/categories` is part of Items), or
    /// `None` when `path` is not a retired path.
    pub fn redirect(path: &str) -> Option<Route> {
        let path = path.split(['?', '#']).next().unwrap_or("");
        let path = path.strip_suffix('/').unwrap_or(path);
        (path == "/categories").then_some(Route::Items)
    }

    /// True when this route is `section` or one of its detail pages, so the
    /// nav can keep the section highlighted on a detail page.
    pub fn in_section(&self, section: &Route) -> bool {
        self.list() == *section
    }
}

/// Game ids are ASCII letters, digits, `_` and `-`; anything else in a
/// path segment (spaces, percent escapes, empty) is not an entity page.
fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_route_parses_back_from_its_own_path() {
        let routes = [
            Route::Home,
            Route::Items,
            Route::Item("iron_sword".into()),
            Route::Monsters,
            Route::Monster("wolf".into()),
            Route::Npcs,
            Route::Npc("leta".into()),
            Route::Conditions,
            Route::Condition("bleed".into()),
            Route::Quests,
            Route::Quest("tutorial".into()),
            Route::Maps,
            Route::Map("fallhaven_1".into()),
            Route::Calculator,
            Route::Wayfinder,
            Route::Credits,
        ];
        for r in routes {
            assert_eq!(
                Route::parse(&r.path()),
                Some(r.clone()),
                "path {}",
                r.path()
            );
        }
    }

    #[test]
    fn paths_are_the_documented_urls() {
        assert_eq!(Route::Home.path(), "/");
        assert_eq!(Route::Items.path(), "/items/");
        assert_eq!(Route::Monster("wolf".into()).path(), "/monsters/wolf/");
        assert_eq!(Route::Npc("leta".into()).path(), "/npcs/leta/");
        assert_eq!(Route::Credits.path(), "/credits/");
    }

    #[test]
    fn query_fragment_and_trailing_slash_do_not_change_the_route() {
        assert_eq!(Route::parse("/items/?focus=x"), Some(Route::Items));
        assert_eq!(
            Route::parse("/monsters/wolf#top"),
            Some(Route::Monster("wolf".into()))
        );
        assert_eq!(Route::parse("/quests/"), Some(Route::Quests));
        assert_eq!(Route::parse(""), Some(Route::Home));
    }

    #[test]
    fn unknown_or_malformed_paths_are_none() {
        for p in [
            "/nope",
            "/items/a/b",
            "/items//",
            "/credits/x",
            "items",
            "/maps/a b",
            "/maps/%20",
        ] {
            assert_eq!(Route::parse(p), None, "path {p:?}");
        }
    }

    #[test]
    fn file_names_with_an_extension_are_not_pages() {
        // Map images are served under /maps/ next to the map pages.
        assert_eq!(
            Route::parse("/maps/aidem_base_1.46b9ba22a52c109e.png"),
            None
        );
        assert_eq!(
            Route::parse("/maps/aidem_base_1"),
            Some(Route::Map("aidem_base_1".into()))
        );
    }

    #[test]
    fn detail_routes_know_their_id_and_their_list() {
        let wolf = Route::Monster("wolf".into());
        assert_eq!(wolf.id(), Some("wolf"));
        assert_eq!(wolf.list(), Route::Monsters);
        assert_eq!(Route::Monsters.id(), None);
        assert_eq!(Route::Monsters.list(), Route::Monsters);
        assert_eq!(Route::Credits.list(), Route::Credits);
    }

    #[test]
    fn a_list_route_builds_its_detail_route() {
        assert_eq!(
            Route::Items.detail("iron_sword"),
            Some(Route::Item("iron_sword".into()))
        );
        assert_eq!(
            Route::Maps.detail("fallhaven_1"),
            Some(Route::Map("fallhaven_1".into()))
        );
        // Pages without detail routes, and detail routes themselves, have none.
        assert_eq!(Route::Calculator.detail("x"), None);
        assert_eq!(Route::Item("a".into()).detail("b"), None);
    }

    #[test]
    fn every_list_route_in_the_nav_with_details_round_trips() {
        // The Calculator and the Wayfinder are single pages with no detail routes.
        for (_, list) in NAV.iter().filter(|(_, r)| *r != Route::Wayfinder && *r != Route::Calculator) {
            let detail = list.detail("some_id").expect("list has a detail route");
            assert_eq!(detail.list(), *list);
            assert_eq!(Route::parse(&detail.path()), Some(detail));
        }
    }

    #[test]
    fn nav_is_in_the_spec_order_and_leaves_out_credits_and_home() {
        let labels: Vec<&str> = NAV.iter().map(|(label, _)| *label).collect();
        assert_eq!(
            labels,
            [
                "Items",
                "Monsters",
                "NPCs",
                "Conditions",
                "Quests",
                "Maps",
                "Calculator",
                "Wayfinder"
            ]
        );
        assert!(NAV
            .iter()
            .all(|(_, r)| *r != Route::Credits && *r != Route::Home));
    }

    #[test]
    fn nav_entry_stays_active_on_its_detail_pages() {
        assert!(Route::Monster("wolf".into()).in_section(&Route::Monsters));
        assert!(Route::Monsters.in_section(&Route::Monsters));
        assert!(!Route::Monster("wolf".into()).in_section(&Route::Items));
        assert!(!Route::Credits.in_section(&Route::Monsters));
    }
}

#[cfg(test)]
mod redirect_tests {
    use super::*;

    #[test]
    fn retired_paths_redirect_and_pages_do_not() {
        assert_eq!(Route::redirect("/categories"), Some(Route::Items));
        assert_eq!(Route::redirect("/categories/"), Some(Route::Items));
        assert_eq!(Route::redirect("/categories?x=1"), Some(Route::Items));
        assert_eq!(Route::redirect("/items"), None);
        assert_eq!(Route::redirect("/categories/sword"), None);
    }
}
