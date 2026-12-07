//! Site data: blobs and manifest, search index, icon atlas.

use dhayavar_data_build::atlas::{self, sprite_cells};
use dhayavar_data_build::blob;
use dhayavar_data_build::load::load_raw;
use dhayavar_data_build::pipeline::{build_dataset, write_site_data, Built};
use dhayavar_data_build::search;
use dhayavar_data_build::warnings::Warning;
use dhayavar_model::*;
use image::RgbaImage;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/game")
}

fn fixture() -> Built {
    build_dataset(load_raw(&fixture_dir()).unwrap()).0
}

fn gunzip(path: &Path) -> Vec<u8> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).unwrap()).read_to_end(&mut out).unwrap();
    out
}

fn read_manifest(dir: &Path) -> Manifest {
    serde_json::from_str(&std::fs::read_to_string(dir.join("manifest.json")).unwrap()).unwrap()
}

#[test]
fn manifest_names_change_when_content_changes() {
    let mut built = fixture();
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let first = blob::write(&built, a.path()).unwrap();
    assert_eq!(read_manifest(a.path()), first, "manifest.json holds the returned manifest");
    assert_eq!(first.format, dhayavar_model::blob::FORMAT_VERSION);
    let names: Vec<&str> = first.files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["core", "maps", "text", "way"]);
    for f in &first.files {
        assert!(f.name_hashed.starts_with(&format!("{}.", f.name)) && f.name_hashed.ends_with(".bin.gz"), "{f:?}");
        let on_disk = std::fs::metadata(a.path().join(&f.name_hashed)).unwrap().len();
        assert_eq!(on_disk, f.bytes_gz);
        assert_eq!(gunzip(&a.path().join(&f.name_hashed)).len() as u64, f.bytes_raw);
    }

    // Same content, same names.
    let again = blob::write(&built, b.path()).unwrap();
    assert_eq!(again, first);

    // Changing only core data renames only the core blob.
    built.core.items[0].name.push_str(" (changed)");
    let c = tempfile::tempdir().unwrap();
    let changed = blob::write(&built, c.path()).unwrap();
    let name = |m: &Manifest, n: &str| m.file(n).unwrap().name_hashed.clone();
    assert_ne!(name(&changed, "core"), name(&first, "core"));
    assert_eq!(name(&changed, "maps"), name(&first, "maps"));
    assert_eq!(name(&changed, "text"), name(&first, "text"));

    // And quest text only the text blob.
    built.text.quest_stages[0][0].push('!');
    let changed2 = blob::write(&built, c.path()).unwrap();
    assert_eq!(name(&changed2, "core"), name(&changed, "core"));
    assert_ne!(name(&changed2, "text"), name(&changed, "text"));
}

#[test]
fn core_blob_roundtrips_to_identical_dataset() {
    let built = fixture();
    assert!(!built.map_details.details.is_empty() && !built.text.quest_stages.is_empty());
    let dir = tempfile::tempdir().unwrap();
    let m = blob::write(&built, dir.path()).unwrap();
    let raw = |n: &str| gunzip(&dir.path().join(&m.file(n).unwrap().name_hashed));
    assert_eq!(Dataset::from_bytes(&raw("core")).unwrap(), built.core);
    assert_eq!(MapDetails::from_bytes(&raw("maps")).unwrap(), built.map_details);
    assert_eq!(TextBlob::from_bytes(&raw("text")).unwrap(), built.text);
    // The blobs are not interchangeable.
    assert!(matches!(Dataset::from_bytes(&raw("maps")), Err(BlobError::WrongKind { .. })));
}

#[test]
fn quest_text_lives_in_the_text_blob_parallel_to_stages() {
    let built = fixture();
    let q = built.quests.iter().position(|q| !q.stages.is_empty()).unwrap();
    assert_eq!(built.text.quest_stages.len(), built.quests.len());
    for (quest, texts) in built.quests.iter().zip(&built.text.quest_stages) {
        assert_eq!(texts.len(), quest.stages.len());
        assert_eq!(texts.len(), quest.graph.nodes.len());
    }
    assert!(!built.text.stage_text(QuestIdx(q as u32), 0).is_empty());
}

fn named_dataset() -> Dataset {
    let mut ds = fixture().core;
    ds.items[0].name = "Iron Sword".into();
    ds.items[1].name = "Swordfish".into();
    ds.quests[0].name = "The Sword of Andor".into();
    ds.items.truncate(2);
    ds.quests.truncate(1);
    ds.actors.clear();
    ds.conditions.clear();
    ds.maps.clear();
    ds
}

#[test]
fn search_finds_prefix_and_substring_case_insensitively() {
    let ds = named_dataset();
    let index = search::build(&ds);
    let hits = index.query("SWORD", 10);
    let got: Vec<(EntityKind, u32, &str)> = hits.iter().map(|h| (h.kind, h.idx, h.name.as_str())).collect();
    assert_eq!(
        got,
        [(EntityKind::Item, 1, "Swordfish"), (EntityKind::Item, 0, "Iron Sword"), (EntityKind::Quest, 0, "The Sword of Andor")],
        "prefix hit first, then substring hits shorter first"
    );
    assert_eq!(index.query("sWoRdF", 10).len(), 1);
    assert!(index.query("", 10).is_empty());
    assert_eq!(index.query("sword", 1).len(), 1);
}

#[test]
fn search_index_covers_every_named_entity_with_its_kind() {
    let built = fixture();
    let index = &built.search;
    let count = |k: EntityKind| index.entries.iter().filter(|e| e.kind == k).count();
    let named = |n: &[&String]| n.iter().filter(|s| !s.trim().is_empty()).count();
    assert_eq!(count(EntityKind::Item), named(&built.items.iter().map(|i| &i.name).collect::<Vec<_>>()));
    let monsters = built.actors.iter().filter(|a| a.kind() == ActorKind::Monster && !a.name.is_empty()).count();
    assert_eq!(count(EntityKind::Monster), monsters);
    assert_eq!(count(EntityKind::Npc), built.actors.iter().filter(|a| !a.name.is_empty()).count() - monsters);
    assert_eq!(count(EntityKind::Condition), named(&built.conditions.iter().map(|c| &c.name).collect::<Vec<_>>()));
    assert_eq!(count(EntityKind::Quest), named(&built.quests.iter().map(|q| &q.name).collect::<Vec<_>>()));
    assert_eq!(count(EntityKind::Map), built.maps.len());
    for e in &index.entries {
        let name = match e.kind {
            EntityKind::Item => &built.items[e.idx as usize].name,
            EntityKind::Monster | EntityKind::Npc => &built.actors[e.idx as usize].name,
            EntityKind::Condition => &built.conditions[e.idx as usize].name,
            EntityKind::Quest => &built.quests[e.idx as usize].name,
            EntityKind::Map => &built.maps[e.idx as usize].name,
        };
        assert_eq!(&e.name, name);
    }
}

/// Color of sprite `index` of sheet number `sheet` in the synthetic sheets.
fn color(sheet: usize, index: u32) -> [u8; 4] {
    [index as u8, (index >> 8) as u8, sheet as u8, 255]
}

/// A game dir whose `res/drawable` holds synthetic sheets (4 sprites per row)
/// for every sheet referenced in `icons`; each sprite is filled with
/// [`color`] and has a black top-left pixel, so every id has distinct pixels.
fn synthetic_game(icons: &BTreeSet<IconId>) -> (tempfile::TempDir, BTreeMap<String, usize>) {
    let mut max: BTreeMap<String, u32> = BTreeMap::new();
    for id in icons {
        let (sheet, i) = id.split_once(':').unwrap();
        let i: u32 = i.parse().unwrap();
        let m = max.entry(sheet.to_string()).or_insert(0);
        *m = (*m).max(i);
    }
    let dir = tempfile::tempdir().unwrap();
    let drawable = dir.path().join("res/drawable");
    std::fs::create_dir_all(&drawable).unwrap();
    let mut numbers = BTreeMap::new();
    for (n, (sheet, max)) in max.iter().enumerate() {
        let (w, h) = sprite_cells(sheet);
        let (sw, sh) = (w as u32 * 32, h as u32 * 32);
        let rows = max / 4 + 1;
        let mut img = RgbaImage::new(4 * sw, rows * sh);
        for (x, y, p) in img.enumerate_pixels_mut() {
            let index = (y / sh) * 4 + x / sw;
            p.0 = if x % sw == 0 && y % sh == 0 { [0, 0, 0, 255] } else { color(n, index) };
        }
        img.save(drawable.join(format!("{sheet}.png"))).unwrap();
        numbers.insert(sheet.clone(), n);
    }
    (dir, numbers)
}

fn open_atlas(dir: &Path, map: &atlas::AtlasMap) -> RgbaImage {
    image::open(dir.join(&map.file)).unwrap().to_rgba8()
}

#[test]
fn atlas_contains_every_icon_referenced_by_dataset() {
    let built = fixture();
    let icons = atlas::referenced_icons(&built);
    assert!(icons.len() >= 3, "fixture refers to icons: {icons:?}");
    // One big-monster sprite as well.
    let mut icons_plus = icons.clone();
    icons_plus.insert("monsters_cyclops:0".into());
    let (game, numbers) = synthetic_game(&icons_plus);
    let out = tempfile::tempdir().unwrap();
    let (map, warnings) = atlas::build(game.path(), out.path(), &icons_plus).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(map.cell_of.len(), icons_plus.len());
    assert!(map.file.starts_with("atlas.") && (map.file.ends_with(".png") || map.file.ends_with(".webp")), "{}", map.file);
    assert_eq!(std::fs::metadata(out.path().join(&map.file)).unwrap().len(), map.bytes);

    let img = open_atlas(out.path(), &map);
    assert_eq!((img.width(), img.height()), (map.width, map.height));
    assert_eq!(map.width, 32 * atlas::ATLAS_COLUMNS as u32);
    for id in &icons_plus {
        let (sheet, i) = id.split_once(':').unwrap();
        let (x, y) = map.cell_of[id];
        let (w, h) = map.size_of[id];
        assert_eq!((w, h), sprite_cells(sheet));
        let (px, py) = (x as u32 * 32, y as u32 * 32);
        let want = color(numbers[sheet], i.parse().unwrap());
        assert_eq!(img.get_pixel(px, py).0, [0, 0, 0, 255], "{id}: top-left marker");
        assert_eq!(img.get_pixel(px + 1, py).0, want, "{id}");
        assert_eq!(img.get_pixel(px + w as u32 * 32 - 1, py + h as u32 * 32 - 1).0, want, "{id}: whole sprite");
    }
    // No two icons overlap.
    let mut cells = BTreeSet::new();
    for (id, &(x, y)) in &map.cell_of {
        let (w, h) = map.size_of[id];
        for dx in 0..w as u16 {
            for dy in 0..h as u16 {
                assert!(cells.insert((x + dx, y + dy)), "{id} overlaps");
            }
        }
    }

    // The layout is deterministic.
    let out2 = tempfile::tempdir().unwrap();
    let (map2, _) = atlas::build(game.path(), out2.path(), &icons_plus).unwrap();
    assert_eq!(map2, map);
}

#[test]
fn unknown_icons_are_warnings_and_identical_sprites_share_a_cell() {
    let mut icons: BTreeSet<IconId> = ["items_a:0", "items_a:1"].map(String::from).into();
    let (game, _) = synthetic_game(&icons);
    // A copy of the sheet under another name: same pixels, so one cell.
    let drawable = game.path().join("res/drawable");
    std::fs::copy(drawable.join("items_a.png"), drawable.join("items_b.png")).unwrap();
    std::fs::write(drawable.join("items_broken.png"), b"not a png").unwrap();
    icons.extend(
        ["items_b:1", "items_a:99", "items_none:0", "nocolon", "items_a:x", "../evil:0", "items_broken:0"].map(String::from),
    );
    let out = tempfile::tempdir().unwrap();
    let (map, warnings) = atlas::build(game.path(), out.path(), &icons).unwrap();
    let unknown: BTreeSet<&str> = warnings
        .iter()
        .map(|w| match w {
            Warning::UnknownIcon { icon, .. } => icon.as_str(),
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    assert_eq!(unknown, ["../evil:0", "items_a:99", "items_a:x", "items_broken:0", "items_none:0", "nocolon"].into());
    assert_eq!(map.cell_of.len(), 3);
    assert_eq!(map.cell_of["items_b:1"], map.cell_of["items_a:1"]);
    assert_ne!(map.cell_of["items_a:0"], map.cell_of["items_a:1"]);
}

#[test]
fn no_icons_write_no_atlas() {
    let out = tempfile::tempdir().unwrap();
    let (map, warnings) = atlas::build(Path::new("does-not-exist"), out.path(), &BTreeSet::new()).unwrap();
    assert!(warnings.is_empty() && map.file.is_empty() && map.cell_of.is_empty());
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 0);
}

#[test]
fn write_site_data_fills_icons_and_atlas_into_the_core_blob() {
    let mut built = fixture();
    let icons = atlas::referenced_icons(&built);
    let (game, _) = synthetic_game(&icons);
    let out = tempfile::tempdir().unwrap();
    let (manifest, warnings) = write_site_data(&mut built, game.path(), out.path()).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(built.icons.keys().cloned().collect::<BTreeSet<_>>(), icons);
    assert!(out.path().join(&built.atlas).is_file());
    let core = gunzip(&out.path().join(&manifest.file("core").unwrap().name_hashed));
    assert_eq!(Dataset::from_bytes(&core).unwrap(), built.core);
    assert!(blob::check_budget(&manifest, 0).is_none());
    assert!(matches!(blob::check_budget(&manifest, 2_000_000), Some(Warning::OverBudget { .. })));
}

#[test]
fn site_data_includes_a_way_blob_that_decodes() {
    let mut built = fixture();
    let icons = atlas::referenced_icons(&built);
    let (game, _) = synthetic_game(&icons);
    let out = tempfile::tempdir().unwrap();
    let (manifest, _) = write_site_data(&mut built, game.path(), out.path()).unwrap();
    let entry = manifest.file("way").expect("the manifest lists the way blob");
    assert!(entry.name_hashed.starts_with("way.") && entry.name_hashed.ends_with(".bin.gz"));
    assert!(out.path().join(&entry.name_hashed).is_file());
    assert!(!built.way.grids.is_empty(), "the fixture has maps, so the way data has grids");
    assert_eq!(blob::read_way(out.path()).unwrap(), built.way);
}

/// The whole site-data step on a real checkout given by `DHAYAVAR_GAME_DIR`:
/// every referenced icon must be in the atlas. Prints sizes and timings.
#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn real_site_data_report() {
    let dir = PathBuf::from(std::env::var("DHAYAVAR_GAME_DIR").expect("set DHAYAVAR_GAME_DIR"));
    let out = match std::env::var("DHAYAVAR_SITE_OUT") {
        Ok(p) => PathBuf::from(p),
        Err(_) => std::env::temp_dir().join("dhayavar-site-data-report"),
    };
    let start = Instant::now();
    let raw = load_raw(&dir).expect("real data loads");
    let t_load = start.elapsed();
    let (mut built, _) = build_dataset(raw);
    let t_build = start.elapsed();
    let icons = atlas::referenced_icons(&built);
    let (manifest, warnings) = write_site_data(&mut built, &dir, &out).unwrap();
    let t_total = start.elapsed();
    for w in &warnings {
        println!("warning: {w}");
    }
    println!("load {t_load:?}, build_dataset {:?}, atlas+blobs {:?}, total {t_total:?}", t_build - t_load, t_total - t_build);
    for f in &manifest.files {
        println!("{:5} raw {:>9} gz {:>9}  {}", f.name, f.bytes_raw, f.bytes_gz, f.name_hashed);
    }
    let atlas_bytes = std::fs::metadata(out.join(&built.atlas)).unwrap().len();
    let img = image::open(out.join(&built.atlas)).unwrap();
    println!("atlas {} {}x{} {} bytes, {} icons", built.atlas, img.width(), img.height(), atlas_bytes, built.icons.len());
    if let Some(w) = blob::check_budget(&manifest, 0) {
        println!("budget: {w}");
    }
    println!("search entries {}", built.search.len());
    for q in ["sword", "wolf", "a"] {
        let t = Instant::now();
        let runs = 100;
        let mut hits = Vec::new();
        for _ in 0..runs {
            hits = built.search.query(q, 20);
        }
        let first: Vec<&str> = hits.iter().take(5).map(|h| h.name.as_str()).collect();
        println!("query {q:?}: {:?} per query, {} hits, first {first:?}", t.elapsed() / runs, hits.len());
    }
    let missing: Vec<&IconId> = icons.iter().filter(|i| !built.icons.contains_key(*i)).collect();
    assert!(missing.is_empty(), "icons missing from the atlas: {missing:?}");
}

#[test]
fn atlas_is_listed_in_the_manifest_and_counted_in_the_budget() {
    let mut built = fixture();
    let icons = atlas::referenced_icons(&built);
    let (game, _) = synthetic_game(&icons);
    let out = tempfile::tempdir().unwrap();
    let (manifest, _) = write_site_data(&mut built, game.path(), out.path()).unwrap();
    assert_eq!(read_manifest(out.path()), manifest);
    let entry = manifest.file("atlas").expect("atlas listed");
    assert_eq!(entry.name_hashed, built.atlas);
    let size = std::fs::metadata(out.path().join(&built.atlas)).unwrap().len();
    assert_eq!((entry.bytes_gz, entry.bytes_raw), (size, size), "images are served as stored");
    assert_eq!(manifest.game_commit, None);

    let core = manifest.file("core").unwrap().bytes_gz;
    // Exactly at the budget with the atlas counted: no warning; one byte over: warning.
    let wasm = blob::FIRST_VISIT_BUDGET_GZ - core - size;
    assert!(blob::check_budget(&manifest, wasm).is_none());
    assert_eq!(
        blob::check_budget(&manifest, wasm + 1),
        Some(Warning::OverBudget { core_gz: core, atlas: size, wasm_gz: wasm + 1, budget: blob::FIRST_VISIT_BUDGET_GZ })
    );
}
