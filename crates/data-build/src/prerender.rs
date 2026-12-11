//! Prerendered pages: a static HTML file for every page of the site.
//!
//! The app is client-side rendered, so without this a crawler (or a visitor
//! before the WASM has loaded) sees an empty page, and GitHub Pages answers
//! every deep link with `404`. Each file is the built `index.html` of the app
//! with the page's title, description, canonical URL, social tags and
//! JSON-LD in the head, and plain HTML in `<div id="prerender">`: the heading,
//! the key facts and real `<a href>` links to related pages. The app removes
//! that block when it starts and renders the real page.
//!
//! Pages are written as `<path>/index.html`. Quests carry no log text, only
//! their name, who starts them and how many stages they have, so a search
//! snippet or a glance at the source cannot spoil the story.

use dhayavar_game_logic::effects::{describe, describe_actor, describe_condition, Perspective};
use dhayavar_game_logic::routes::Route;
use dhayavar_game_logic::seo::{canonical_url, meta_for, Meta};
use dhayavar_game_logic::site::{CONTACT_EMAIL, FORUM_URL, PLAY_STORE_URL, SITE_NAME};
use dhayavar_model::{Actor, ActorKind, Dataset, MapImages};
use serde_json::json;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// What the build needs to know about where the site lives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteConfig {
    /// Origin of the site without a trailing slash, e.g. `https://dhayavar-handbook.github.io`.
    pub site_url: String,
    /// Date of the data (`YYYY-MM-DD`) for the sitemap's `lastmod`; empty to leave it out.
    pub lastmod: String,
}

/// One file of the output: its path relative to `dist` and its content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageFile {
    pub path: String,
    pub html: String,
}

/// Every page that gets a file: the home page, the section lists, Credits and
/// each entity that has a page. Quests the game keeps out of its own log are
/// left out (they are development flags). Order is stable.
pub fn all_routes(ds: &Dataset) -> Vec<Route> {
    let mut routes = vec![Route::Home, Route::Items, Route::Monsters, Route::Npcs, Route::Conditions, Route::Quests, Route::Maps, Route::Calculator, Route::Wayfinder, Route::Credits];
    routes.extend(ds.items.iter().map(|i| Route::Item(i.id.clone())));
    routes.extend(ds.actors.iter().filter(|a| a.kind() == ActorKind::Monster).map(|a| Route::Monster(a.id.clone())));
    routes.extend(ds.actors.iter().filter(|a| a.is_person()).map(|a| Route::Npc(a.id.clone())));
    routes.extend(ds.conditions.iter().map(|c| Route::Condition(c.id.clone())));
    routes.extend(ds.quests.iter().filter(|q| q.show_in_log).map(|q| Route::Quest(q.id.clone())));
    routes.extend(ds.maps.iter().map(|m| Route::Map(m.id.clone())));
    routes
}

/// File a route is written to: `index.html` for the home page, else `<path>/index.html`.
pub fn file_path(route: &Route) -> String {
    match route {
        Route::Home => "index.html".into(),
        other => format!("{}/index.html", other.path().trim_matches('/')),
    }
}

/// HTML-escapes text for element content and double-quoted attributes.
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

fn link(route: &Route, text: &str) -> String {
    format!("<a href=\"{}\">{}</a>", esc(&route.path()), esc(text))
}

fn list<I: IntoIterator<Item = String>>(items: I) -> String {
    let mut s = String::from("<ul>");
    for i in items {
        let _ = write!(s, "<li>{i}</li>");
    }
    s.push_str("</ul>");
    s
}

fn actor_link(a: &Actor) -> String {
    match a.kind() {
        ActorKind::Monster => link(&Route::Monster(a.id.clone()), &a.name),
        ActorKind::Npc => link(&Route::Npc(a.id.clone()), &a.name),
    }
}

fn effects_html(groups: Vec<dhayavar_game_logic::effects::EffectGroup>) -> String {
    let mut s = String::new();
    for g in groups {
        let _ = write!(s, "<h3>{}</h3>{}", esc(&g.trigger), list(g.lines.iter().map(|l| esc(l))));
    }
    s
}

fn section(title: &str, body: String) -> String {
    if body.is_empty() {
        String::new()
    } else {
        format!("<h2>{}</h2>{body}", esc(title))
    }
}

/// The plain-HTML body of a page (without the surrounding block), or `None`
/// when the route has no page.
fn body_of(route: &Route, ds: &Dataset, images: &MapImages) -> Option<String> {
    let map_links = |maps: &[dhayavar_model::MapIdx]| {
        list(maps.iter().filter_map(|m| ds.maps.get(m.index())).map(|m| link(&Route::Map(m.id.clone()), &m.name)))
    };
    Some(match route {
        Route::Home => {
            let mut s = format!("<h1>Andor's Trail guide and database</h1><p>{} is an unofficial fan guide and reference for the game Andor's Trail: a database of every item, monster, character, quest, condition and map, plus a Wayfinder route planner that finds the shortest walk between any two places.</p>", esc(SITE_NAME));
            s.push_str(&list([
                link(&Route::Items, &format!("Items ({})", ds.items.len())),
                link(&Route::Monsters, "Monsters"),
                link(&Route::Npcs, "NPCs"),
                link(&Route::Conditions, &format!("Conditions ({})", ds.conditions.len())),
                link(&Route::Quests, "Quests"),
                link(&Route::Maps, &format!("Maps ({})", ds.maps.len())),
                link(&Route::Wayfinder, "Wayfinder"),
            ]));
            s
        }
        Route::Items => format!("<h1>Items</h1>{}", list(ds.items.iter().map(|i| link(&Route::Item(i.id.clone()), &i.name)))),
        Route::Monsters => format!(
            "<h1>Monsters</h1>{}",
            list(ds.actors.iter().filter(|a| a.kind() == ActorKind::Monster && !a.friendly).map(|a| link(&Route::Monster(a.id.clone()), &a.name)))
        ),
        Route::Npcs => format!("<h1>NPCs</h1>{}", list(ds.actors.iter().filter(|a| a.is_person()).map(|a| link(&Route::Npc(a.id.clone()), &a.name)))),
        Route::Conditions => format!("<h1>Conditions</h1>{}", list(ds.conditions.iter().map(|c| link(&Route::Condition(c.id.clone()), &c.name)))),
        Route::Quests => format!("<h1>Quests</h1>{}", list(ds.quests.iter().filter(|q| q.show_in_log).map(|q| link(&Route::Quest(q.id.clone()), &q.name)))),
        Route::Maps => format!("<h1>Maps</h1>{}", list(ds.maps.iter().map(|m| link(&Route::Map(m.id.clone()), &m.name)))),
        Route::Credits => format!(
            "<h1>Credits</h1><p>{} is an unofficial fan site. Andor's Trail, its art and its data belong to their authors: see the <a href=\"{}\">game's forum</a> and the <a href=\"{}\">Google Play page</a>.</p>",
            esc(SITE_NAME),
            esc(FORUM_URL),
            esc(PLAY_STORE_URL)
        ),
        Route::Wayfinder => format!(
            "<h1>Wayfinder: Andor's Trail route planner</h1><p>The Wayfinder finds the shortest walk between any two places in Andor's Trail. Pick a start tile and an end tile on any two maps and it gives the route step by step, drawn on the world map and on each map along the way. This page needs JavaScript.</p><h2>How it works</h2><ul><li>Choose where you are and where you want to go, on the same map or on two different ones.</li><li>The route crosses from map to map through their exits, and takes the fewest diagonal steps among the shortest paths.</li><li>If a step does not work for you, for example a blocked passage, block it and the route is worked out again.</li></ul><h2>Plan around the handbook</h2><p>Look up the {maps}, the {npcs} who live at your destination, the {quests} that send you there, and the {monsters} you will meet on the way.</p>",
            maps = link(&Route::Maps, "maps"),
            npcs = link(&Route::Npcs, "characters"),
            quests = link(&Route::Quests, "quests"),
            monsters = link(&Route::Monsters, "monsters"),
        ),
        Route::Calculator => format!(
            "<h1>Andor's Trail build calculator</h1><p>The calculator shows what a character build does against a monster in Andor's Trail: damage per turn, turns to kill and the HP lost per kill. Pick a level, equipment, skills and conditions, choose an opponent, and the result updates as you change them. This page needs JavaScript.</p><h2>What you can set</h2><ul><li>Character level and where the level-up points go.</li><li>Equipment in every slot, including a main hand and an off hand, from every item in the game.</li><li>Skills, including the levels a quest gives for free, which you tick one by one.</li><li>Active conditions, and a horde of enemies instead of one.</li></ul><h2>What it shows</h2><ul><li>Your damage, attack chance, block chance, damage resistance, critical hits and move cost.</li><li>The opponent's icon, stats and effects, with a link to its full page.</li><li>The conditions in effect on you and the conditions your build can cause, each with its icon.</li><li>Difficulty, damage per turn, turns to kill, and the HP gained or lost per turn and per kill.</li></ul><p>A build is kept in the address, so you can copy the link, export the code, or import an old link.</p><h2>Questions</h2><h3>How is damage per turn worked out?</h3><p>Hit chance times the average damage of a successful hit times the number of attacks you can make in a turn, which is your maximum AP divided by the attack cost, rounded down.</p><h3>Which monsters can I test a build against?</h3><p>Every monster in the game. The calculator shows the monster's icon, hit points, damage, block chance, damage resistance, critical hits, experience and the effects it has when it hits you, when you hit it and when it dies.</p><h3>Does it include conditions?</h3><p>Yes. Conditions your equipment puts on you, conditions you add yourself, and the conditions your items and skills can inflict on the enemy or on you are all listed with their magnitude and a link to the condition. An immunity always wins.</p><h3>Can I use a two-handed weapon with an off hand item?</h3><p>No. A two-handed weapon fills both hands, so the off hand slot is blocked while one is equipped. Otherwise the off hand takes a shield or a second one-handed weapon.</p><h3>How do quest reward skills work?</h3><p>Weapon and armor proficiencies can only be started by a quest reward, which gives the first level at once. Rewards that are a choice, such as the Pangitain reward, let you take only one.</p><h2>Look things up</h2><p>See the {items} to equip, the {monsters} to fight, the {conditions} that change a fight and the {quests} that give skill rewards.</p>",
            items = link(&Route::Items, "items"),
            monsters = link(&Route::Monsters, "monsters"),
            conditions = link(&Route::Conditions, "conditions"),
            quests = link(&Route::Quests, "quests"),
        ),
        Route::Item(id) => {
            let i = ds.items.iter().find(|i| &i.id == id)?;
            let category = ds.categories.iter().find(|c| c.id == i.category).map_or(i.category.as_str(), |c| c.name.as_str());
            let mut s = format!("<h1>{}</h1>", esc(&i.name));
            if !i.description.trim().is_empty() {
                let _ = write!(s, "<p>{}</p>", esc(i.description.trim()));
            }
            let _ = write!(s, "<dl><dt>Category</dt><dd>{}</dd><dt>Base price</dt><dd>{} gold</dd></dl>", esc(category), i.base_price);
            s.push_str(&effects_html(describe(&i.effects, ds, Perspective::Item)));
            s.push_str(&section(
                "Sold by",
                list(i.sold_by.iter().filter_map(|a| ds.actors.get(a.index())).map(actor_link)),
            ));
            s.push_str(&section(
                "Dropped by",
                list(i.dropped_by.iter().filter_map(|d| ds.actors.get(d.actor.index())).map(actor_link)),
            ));
            s.push_str(&section(
                "Given by quests",
                list(i.given_by_quests.iter().filter_map(|(q, _)| ds.quests.get(q.index())).filter(|q| q.show_in_log).map(|q| link(&Route::Quest(q.id.clone()), &q.name))),
            ));
            s
        }
        Route::Monster(id) => {
            let a = ds.actors.iter().find(|a| &a.id == id && a.kind() == ActorKind::Monster)?;
            let mut s = format!("<h1>{}</h1>", esc(&a.name));
            let _ = write!(
                s,
                "<dl><dt>Hit points</dt><dd>{}</dd><dt>Damage</dt><dd>{}-{}</dd><dt>Attack chance</dt><dd>{}%</dd><dt>Block chance</dt><dd>{}%</dd><dt>Damage resistance</dt><dd>{}</dd><dt>Experience</dt><dd>{}</dd></dl>",
                a.max_hp, a.damage_min, a.damage_max, a.attack_chance, a.block_chance, a.damage_resistance, a.exp
            );
            s.push_str(&effects_html(describe_actor(&a.effects, ds)));
            if let Some(list_) = a.droplist.and_then(|d| ds.droplists.get(d.index())) {
                s.push_str(&section(
                    "Drops",
                    list(list_.entries.iter().filter_map(|e| ds.items.get(e.item.index())).map(|i| link(&Route::Item(i.id.clone()), &i.name))),
                ));
            }
            s.push_str(&section("Found on", map_links(&a.locations)));
            s
        }
        Route::Npc(id) => {
            let a = ds.actors.iter().find(|a| &a.id == id && a.is_person())?;
            let mut s = format!("<h1>{}</h1>", esc(&a.name));
            s.push_str(&section(
                "Sells",
                list(a.shop.iter().filter_map(|e| ds.items.get(e.item.index()).map(|i| (i, e))).map(|(i, e)| format!("{} ({} gold)", link(&Route::Item(i.id.clone()), &i.name), e.price))),
            ));
            s.push_str(&section(
                "Quests",
                list(a.quests.iter().filter_map(|q| ds.quests.get(q.index())).filter(|q| q.show_in_log).map(|q| link(&Route::Quest(q.id.clone()), &q.name))),
            ));
            s.push_str(&section("Found on", map_links(&a.locations)));
            if a.kind() == ActorKind::Monster {
                let _ = write!(s, "<p>{}</p>", link(&Route::Monster(a.id.clone()), &format!("Fight stats for {}", a.name)));
            }
            s
        }
        Route::Condition(id) => {
            let c = ds.conditions.iter().find(|c| &c.id == id)?;
            let mut s = format!("<h1>{}</h1>", esc(&c.name));
            if !c.description.trim().is_empty() {
                let _ = write!(s, "<p>{}</p>", esc(c.description.trim()));
            }
            let lines = describe_condition(c);
            if !lines.is_empty() {
                s.push_str(&list(lines.iter().map(|l| esc(l))));
            }
            s
        }
        Route::Quest(id) => {
            let q = ds.quests.iter().find(|q| &q.id == id && q.show_in_log)?;
            let mut s = format!("<h1>{}</h1><p>{} stages.</p>", esc(&q.name), q.stages.len());
            if let Some(a) = q.starts_with.and_then(|a| ds.actors.get(a.index())) {
                let _ = write!(s, "<p>Started by {}.</p>", actor_link(a));
            }
            s
        }
        Route::Map(id) => {
            let m = ds.maps.iter().find(|m| &m.id == id)?;
            let mut s = format!("<h1>{}</h1>", esc(&m.name));
            if let Some(img) = images.maps.get(&m.id) {
                let _ = write!(s, "<img src=\"/maps/{}\" width=\"{}\" height=\"{}\" alt=\"Map of {}\">", esc(&img.file), img.width, img.height, esc(&m.name));
            }
            s.push_str(&section(
                "Monsters and characters",
                list(m.actors.iter().filter_map(|a| ds.actors.get(a.index())).map(actor_link)),
            ));
            s.push_str(&section("Exits to", map_links(&m.exits)));
            s
        }
    })
}

/// The site frame shared by every prerendered page: navigation and footer
/// with the contact address, as the app shows them.
fn frame(body: &str) -> String {
    let nav = [
        ("Items", Route::Items),
        ("Monsters", Route::Monsters),
        ("NPCs", Route::Npcs),
        ("Conditions", Route::Conditions),
        ("Quests", Route::Quests),
        ("Maps", Route::Maps),
        ("Calculator", Route::Calculator),
        ("Wayfinder", Route::Wayfinder),
    ]
    .iter()
    .map(|(label, r)| link(r, label))
    .collect::<Vec<_>>()
    .join(" ");
    format!(
        "<div id=\"prerender\"><header><a href=\"/\">{}</a> <nav>{nav}</nav></header><main>{body}</main><footer><p>{} is an unofficial fan site for the game Andor's Trail. {}</p><p>Corrections to the data, or a bug? Write to <a href=\"mailto:{CONTACT_EMAIL}\">{CONTACT_EMAIL}</a>.</p></footer></div>",
        esc(SITE_NAME),
        esc(SITE_NAME),
        link(&Route::Credits, "Credits and attribution")
    )
}

fn json_ld(route: &Route, meta: &Meta, canonical: &str, site_url: &str, ds: &Dataset) -> String {
    let home = canonical_url(site_url, &Route::Home);
    let value = match route {
        Route::Home => json!({"@context": "https://schema.org", "@type": "WebSite", "name": SITE_NAME, "url": home}),
        _ => {
            let list = route.list();
            let list_meta_name = meta_for(&list, ds).map(|_| list_label(&list)).unwrap_or_default();
            let mut crumbs = vec![(SITE_NAME.to_string(), home.clone())];
            if list != Route::Home {
                crumbs.push((list_meta_name, canonical_url(site_url, &list)));
            }
            if route.id().is_some() {
                crumbs.push((meta.title.split(" · ").next().unwrap_or_default().to_string(), canonical.to_string()));
            }
            let items: Vec<_> = crumbs
                .iter()
                .enumerate()
                .map(|(i, (name, url))| json!({"@type": "ListItem", "position": i + 1, "name": name, "item": url}))
                .collect();
            let mut graph = vec![
                json!({"@type": "BreadcrumbList", "itemListElement": items}),
                json!({"@type": "WebPage", "name": meta.title, "description": meta.description, "url": canonical,
                       "isPartOf": {"@type": "WebSite", "name": SITE_NAME, "url": home}}),
            ];
            if matches!(route, Route::Wayfinder | Route::Calculator) {
                graph.push(json!({"@type": "WebApplication", "name": list_label(route), "url": canonical, "description": meta.description,
                                  "applicationCategory": "GameApplication", "operatingSystem": "Any", "browserRequirements": "Requires JavaScript",
                                  "isAccessibleForFree": true, "offers": {"@type": "Offer", "price": "0", "priceCurrency": "USD"},
                                  "inLanguage": "en"}));
            }
            if matches!(route, Route::Calculator) {
                graph.push(json!({"@type": "FAQPage", "mainEntity": [
                    {"@type": "Question", "name": "How is damage per turn worked out?", "acceptedAnswer": {"@type": "Answer", "text": "Hit chance times the average damage of a successful hit times the number of attacks you can make in a turn, which is your maximum AP divided by the attack cost, rounded down."}},
                    {"@type": "Question", "name": "Which monsters can I test a build against?", "acceptedAnswer": {"@type": "Answer", "text": "Every monster in the game. The calculator shows the monster's icon, hit points, damage, block chance, damage resistance, critical hits, experience and the effects it has when it hits you, when you hit it and when it dies."}},
                    {"@type": "Question", "name": "Does it include conditions?", "acceptedAnswer": {"@type": "Answer", "text": "Yes. Conditions your equipment puts on you, conditions you add yourself, and the conditions your items and skills can inflict on the enemy or on you are all listed with their magnitude and a link to the condition. An immunity always wins."}},
                    {"@type": "Question", "name": "Can I use a two-handed weapon with an off hand item?", "acceptedAnswer": {"@type": "Answer", "text": "No. A two-handed weapon fills both hands, so the off hand slot is blocked while one is equipped. Otherwise the off hand takes a shield or a second one-handed weapon."}},
                    {"@type": "Question", "name": "How do quest reward skills work?", "acceptedAnswer": {"@type": "Answer", "text": "Weapon and armor proficiencies can only be started by a quest reward, which gives the first level at once. Rewards that are a choice, such as the Pangitain reward, let you take only one."}}
                ]}));
            }
            json!({"@context": "https://schema.org", "@graph": graph})
        }
    };
    // `<` is escaped so no text can close the script element.
    value.to_string().replace('<', "\\u003c")
}

fn list_label(route: &Route) -> String {
    match route {
        Route::Items => "Items",
        Route::Monsters => "Monsters",
        Route::Npcs => "NPCs",
        Route::Conditions => "Conditions",
        Route::Quests => "Quests",
        Route::Maps => "Maps",
        Route::Credits => "Credits",
        Route::Calculator => "Calculator",
        Route::Wayfinder => "Wayfinder",
        _ => SITE_NAME,
    }
    .to_string()
}

fn head_tags(meta: &Meta, canonical: Option<&str>, og_image: Option<&str>, ld: Option<&str>) -> String {
    let mut s = format!("<title>{}</title>\n    <meta name=\"description\" content=\"{}\">", esc(&meta.title), esc(&meta.description));
    if meta.noindex {
        s.push_str("\n    <meta name=\"robots\" content=\"noindex\">");
    }
    if let Some(url) = canonical {
        let _ = write!(s, "\n    <link rel=\"canonical\" href=\"{}\">\n    <meta property=\"og:url\" content=\"{}\">", esc(url), esc(url));
    }
    let _ = write!(
        s,
        "\n    <meta property=\"og:site_name\" content=\"{}\">\n    <meta property=\"og:type\" content=\"website\">\n    <meta property=\"og:title\" content=\"{}\">\n    <meta property=\"og:description\" content=\"{}\">\n    <meta name=\"twitter:card\" content=\"{}\">",
        esc(SITE_NAME),
        esc(&meta.title),
        esc(&meta.description),
        if og_image.is_some() { "summary_large_image" } else { "summary" }
    );
    if let Some(img) = og_image {
        let _ = write!(s, "\n    <meta property=\"og:image\" content=\"{}\">", esc(img));
    }
    if let Some(ld) = ld {
        let _ = write!(s, "\n    <script type=\"application/ld+json\">{ld}</script>");
    }
    s
}

const TITLE_TAG: &str = "<title>Dhayavar Handbook</title>";

/// Puts a page's head tags and body into the app's `index.html` (`shell`).
fn fill(shell: &str, head: &str, body: &str) -> String {
    let with_head = shell.replacen(TITLE_TAG, head, 1);
    match with_head.find("<body>") {
        Some(i) => {
            let at = i + "<body>".len();
            format!("{}\n    {body}{}", &with_head[..at], &with_head[at..])
        }
        None => with_head,
    }
}

/// Renders one page from the app shell, or `None` when `route` has no page.
pub fn render_page(route: &Route, ds: &Dataset, cfg: &SiteConfig, shell: &str, images: &MapImages) -> Option<PageFile> {
    let body = body_of(route, ds, images)?;
    let meta = meta_for(route, ds)?;
    let canonical = canonical_url(&cfg.site_url, route);
    let og_image = match route {
        Route::Map(id) => images.maps.get(id).map(|i| format!("{}/maps/{}", cfg.site_url.trim_end_matches('/'), i.thumb)),
        _ => None,
    };
    let ld = json_ld(route, &meta, &canonical, &cfg.site_url, ds);
    let head = head_tags(&meta, Some(&canonical), og_image.as_deref(), Some(&ld));
    Some(PageFile { path: file_path(route), html: fill(shell, &head, &frame(&body)) })
}

/// `404.html`: the app shell with a not-found page that search engines are
/// told to leave out. GitHub Pages serves it, with status 404, for any path
/// that is not a file.
pub fn not_found_page(shell: &str) -> PageFile {
    let meta = Meta { title: format!("Page not found · {SITE_NAME}"), description: "There is nothing at this address.".into(), noindex: true };
    let body = frame(&format!("<h1>Page not found</h1><p>There is nothing at this address. {}</p>", link(&Route::Home, "Back to the start page")));
    PageFile { path: "404.html".into(), html: fill(shell, &head_tags(&meta, None, None, None), &body) }
}

/// `sitemap.xml` listing `routes` (all indexable pages).
pub fn sitemap(routes: &[Route], cfg: &SiteConfig) -> String {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
    for r in routes {
        let _ = write!(s, "  <url><loc>{}</loc>", esc(&canonical_url(&cfg.site_url, r)));
        if !cfg.lastmod.is_empty() {
            let _ = write!(s, "<lastmod>{}</lastmod>", esc(&cfg.lastmod));
        }
        s.push_str("</url>\n");
    }
    s.push_str("</urlset>\n");
    s
}

/// `robots.txt`: everything may be crawled; points to the sitemap.
pub fn robots(cfg: &SiteConfig) -> String {
    format!("User-agent: *\nAllow: /\n\nSitemap: {}/sitemap.xml\n", cfg.site_url.trim_end_matches('/'))
}

/// Writes every page, `404.html`, `sitemap.xml` and `robots.txt` into `dist`,
/// built on `dist/index.html` (the app shell, which the home page then
/// replaces). Refuses a shell that was already prerendered. Returns the
/// number of pages written.
pub fn write_site(dist: &Path, ds: &Dataset, cfg: &SiteConfig) -> io::Result<usize> {
    let shell = fs::read_to_string(dist.join("index.html"))?;
    if shell.contains("id=\"prerender\"") || !shell.contains(TITLE_TAG) || !shell.contains("<body>") {
        return Err(io::Error::other("dist/index.html is not a fresh app shell (already prerendered, or not built by trunk): rebuild the app first"));
    }
    let images: MapImages = fs::read_to_string(dist.join("maps").join("maps.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let routes = all_routes(ds);
    let mut written = 0;
    for route in &routes {
        if let Some(page) = render_page(route, ds, cfg, &shell, &images) {
            let target: PathBuf = dist.join(&page.path);
            if let Some(dir) = target.parent() {
                fs::create_dir_all(dir)?;
            }
            fs::write(target, page.html)?;
            written += 1;
        }
    }
    let nf = not_found_page(&shell);
    fs::write(dist.join(nf.path), nf.html)?;
    fs::write(dist.join("sitemap.xml"), sitemap(&routes, cfg))?;
    fs::write(dist.join("robots.txt"), robots(cfg))?;
    Ok(written)
}
