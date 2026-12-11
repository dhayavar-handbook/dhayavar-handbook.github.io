//! Prerendered pages, sitemap and robots.txt, built from the fixture game.

use dhayavar_data_build::load::load_raw;
use dhayavar_data_build::pipeline::{build_dataset, Built};
use dhayavar_data_build::prerender::*;
use dhayavar_game_logic::routes::Route;
use dhayavar_game_logic::seo::{canonical_url, meta_for, MAX_DESCRIPTION};
use dhayavar_game_logic::site::{CONTACT_EMAIL, SITE_NAME};
use dhayavar_model::MapImages;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const SHELL: &str = "<!DOCTYPE html><html><head><title>Dhayavar Handbook</title></head><body></body></html>";

fn fixture() -> Built {
    build_dataset(load_raw(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/game")).unwrap()).0
}

fn cfg() -> SiteConfig {
    SiteConfig { site_url: "https://handbook.example".into(), lastmod: "2026-12-04".into() }
}

fn pages(built: &Built) -> Vec<(Route, PageFile)> {
    let images = MapImages::default();
    all_routes(&built.core)
        .into_iter()
        .map(|r| {
            let p = render_page(&r, &built.core, &cfg(), SHELL, &images).unwrap_or_else(|| panic!("no page for {r:?}"));
            (r, p)
        })
        .collect()
}

#[test]
fn every_route_has_a_unique_title_naming_the_site() {
    let built = fixture();
    let mut seen = HashSet::new();
    for r in all_routes(&built.core) {
        let t = meta_for(&r, &built.core).unwrap().title;
        assert!(t.contains(SITE_NAME), "{t}");
        assert!(seen.insert(t.clone()), "duplicate title {t}");
    }
}

#[test]
fn descriptions_are_nonempty_and_short() {
    let built = fixture();
    for r in all_routes(&built.core) {
        let d = meta_for(&r, &built.core).unwrap().description;
        assert!(!d.is_empty() && d.chars().count() <= MAX_DESCRIPTION, "{r:?}: {d}");
    }
}

#[test]
fn canonical_is_absolute_and_has_no_query() {
    let built = fixture();
    for (r, p) in pages(&built) {
        let c = canonical_url("https://handbook.example", &r);
        assert!(c.starts_with("https://handbook.example/") && !c.contains('?'), "{c}");
        assert!(p.html.contains(&format!("<link rel=\"canonical\" href=\"{c}\">")), "{}", p.path);
    }
}

#[test]
fn quest_pages_hold_no_stage_text() {
    let built = fixture();
    let mut checked = 0;
    for (qi, q) in built.core.quests.iter().enumerate().filter(|(_, q)| q.show_in_log) {
        let route = Route::Quest(q.id.clone());
        let page = render_page(&route, &built.core, &cfg(), SHELL, &MapImages::default()).unwrap();
        for s in 0..q.stages.len() {
            let text = built.text.stage_text(dhayavar_model::QuestIdx(qi as u32), s);
            if text.len() > 8 {
                assert!(!page.html.contains(text), "stage text of {} in the page", q.id);
                checked += 1;
            }
        }
    }
    assert!(checked > 0, "the fixture has quest text to check against");
}

#[test]
fn pages_are_files_and_the_home_page_is_index_html() {
    assert_eq!(file_path(&Route::Home), "index.html");
    assert_eq!(file_path(&Route::Items), "items/index.html");
    assert_eq!(file_path(&Route::Monster("wolf".into())), "monsters/wolf/index.html");
    let built = fixture();
    let paths: HashSet<_> = pages(&built).into_iter().map(|(_, p)| p.path).collect();
    assert_eq!(paths.len(), all_routes(&built.core).len(), "no two pages share a file");
}

#[test]
fn json_ld_parses_and_breadcrumbs_have_the_right_depth() {
    let built = fixture();
    for (r, p) in pages(&built) {
        let start = p.html.find("<script type=\"application/ld+json\">").expect("json-ld") + "<script type=\"application/ld+json\">".len();
        let end = p.html[start..].find("</script>").unwrap() + start;
        let v: serde_json::Value = serde_json::from_str(&p.html[start..end]).expect("valid json");
        match &r {
            Route::Home => assert_eq!(v["@type"], "WebSite"),
            _ => {
                let depth = v["@graph"][0]["itemListElement"].as_array().unwrap().len();
                let want = match (&r, r.id()) { (_, Some(_)) => 3, _ => 2 };
                assert_eq!(depth, want, "{r:?}");
            }
        }
    }
}

#[test]
fn every_page_has_one_h1_and_real_links() {
    let built = fixture();
    for (r, p) in pages(&built) {
        assert_eq!(p.html.matches("<h1>").count(), 1, "{r:?}");
        assert!(p.html.contains("<div id=\"prerender\">") && p.html.contains("<a href=\"/items/\">"), "{r:?}");
    }
}

#[test]
fn prerender_writes_a_wayfinder_page_in_the_sitemap() {
    let built = fixture();
    let (_, page) = pages(&built).into_iter().find(|(r, _)| *r == Route::Wayfinder).expect("a Wayfinder page");
    assert_eq!(page.path, "wayfinder/index.html");
    assert!(page.html.contains("<h1>Wayfinder: Andor's Trail route planner</h1>"), "{}", page.html);
    assert!(page.html.contains("<title>Wayfinder: Andor&#39;s Trail route planner"), "{}", page.html);
    assert!(page.html.contains("\"WebApplication\"") && page.html.contains("href=\"/quests/\""), "structured data and internal links");
    assert!(page.html.contains("<link rel=\"canonical\" href=\"https://handbook.example/wayfinder/\">"));
    assert!(page.html.contains("<a href=\"/wayfinder/\">Wayfinder</a>"), "the frame's nav links to it");
}

#[test]
fn prerender_writes_a_calculator_page_in_the_sitemap() {
    let built = fixture();
    let (_, page) = pages(&built).into_iter().find(|(r, _)| *r == Route::Calculator).expect("a Calculator page");
    assert_eq!(page.path, "calculator/index.html");
    assert!(page.html.contains("<h1>Andor's Trail build calculator</h1>"), "{}", page.html);
    assert!(page.html.contains("<link rel=\"canonical\" href=\"https://handbook.example/calculator/\">"));
    assert!(page.html.contains("\"WebApplication\"") && page.html.contains("\"FAQPage\""), "structured data");
    assert!(page.html.contains("<h2>Questions</h2>") && page.html.contains("href=\"/quests/\""), "visible FAQ and a quests link");
    assert!(page.html.contains("<a href=\"/calculator/\">Calculator</a>"), "the frame's nav links to it");
    assert!(page.html.contains("href=\"/monsters/\"") && page.html.contains("href=\"/items/\""), "internal links");
    let xml = sitemap(&all_routes(&built.core), &cfg());
    assert!(xml.contains("<loc>https://handbook.example/calculator/</loc>"), "the Calculator is in the sitemap");
}

#[test]
fn text_from_the_game_is_escaped() {
    assert_eq!(esc("<b>\"x\" & 'y'</b>"), "&lt;b&gt;&quot;x&quot; &amp; &#39;y&#39;&lt;/b&gt;");
}

#[test]
fn unknown_entities_have_no_page() {
    let built = fixture();
    assert!(render_page(&Route::Monster("nope".into()), &built.core, &cfg(), SHELL, &MapImages::default()).is_none());
}

#[test]
fn not_found_page_is_noindex_and_has_no_canonical() {
    let p = not_found_page(SHELL);
    assert_eq!(p.path, "404.html");
    assert!(p.html.contains("<meta name=\"robots\" content=\"noindex\">") && !p.html.contains("canonical"));
}

#[test]
fn sitemap_lists_every_route_and_robots_points_to_it() {
    let built = fixture();
    let routes = all_routes(&built.core);
    let xml = sitemap(&routes, &cfg());
    assert_eq!(xml.matches("<loc>").count(), routes.len());
    assert!(xml.contains("<loc>https://handbook.example/</loc><lastmod>2026-12-04</lastmod>"));
    assert!(xml.contains("<loc>https://handbook.example/wayfinder/</loc>"), "the Wayfinder is in the sitemap");
    assert!(robots(&cfg()).contains("Sitemap: https://handbook.example/sitemap.xml"));
}

#[test]
fn written_site_contains_no_email_but_the_contact_address() {
    let built = fixture();
    let dist = tempfile::tempdir().unwrap();
    std::fs::write(dist.path().join("index.html"), SHELL.replace("<body>", "<body>")).unwrap();
    let n = write_site(dist.path(), &built.core, &cfg()).unwrap();
    assert_eq!(n, all_routes(&built.core).len());
    assert!(dist.path().join("404.html").is_file() && dist.path().join("sitemap.xml").is_file() && dist.path().join("robots.txt").is_file());
    // The shell is now prerendered: a second run is refused instead of nesting pages.
    assert!(write_site(dist.path(), &built.core, &cfg()).is_err());

    let mut stack: Vec<PathBuf> = vec![dist.path().to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let text = std::fs::read_to_string(&p).unwrap();
            for (i, _) in text.match_indices('@') {
                let rest = &text[i..];
                let before = text[..i].chars().rev().take_while(|c| c.is_alphanumeric() || "._-".contains(*c)).count();
                let after = rest[1..].chars().take_while(|c| c.is_alphanumeric() || ".-".contains(*c)).count();
                if before > 0 && after > 0 {
                    let start = i - before;
                    let end = i + 1 + after;
                    assert_eq!(&text[start..end], CONTACT_EMAIL, "email-like string in {}", p.display());
                }
            }
        }
    }
}
