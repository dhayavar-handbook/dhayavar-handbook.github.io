//! Map renderer: pixels, layer order, flips, missing art, cache and manifest.
//!
//! The tilesheets are generated here (a few pixels each); no game art is
//! committed.

use base64::Engine;
use dhayavar_data_build::raw::RawMapFile;
use dhayavar_data_build::render::{self, Tilesheets, FLIP_D, FLIP_H, FLIP_V};
use dhayavar_data_build::tmx;
use dhayavar_data_build::warnings::Warning;
use dhayavar_model::MapImages;
use flate2::{write::ZlibEncoder, Compression};
use image::{Rgba, RgbaImage};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Tile size of the fixtures, in pixels.
const T: u32 = 4;

fn encode(gids: &[u32]) -> String {
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    for g in gids {
        z.write_all(&g.to_le_bytes()).unwrap();
    }
    base64::engine::general_purpose::STANDARD.encode(z.finish().unwrap())
}

/// A TMX with tilesets `a.png` (firstgid 1) and `b.png` (firstgid 5), each
/// 2x2 tiles of `T` pixels, and the given `(name, gids)` layers.
fn tmx(width: u32, height: u32, layers: &[(&str, Vec<u32>)]) -> String {
    let mut s = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE map SYSTEM "https://mapeditor.org/dtd/1.0/map.dtd">
<map version="1.0" orientation="orthogonal" width="{width}" height="{height}" tilewidth="{T}" tileheight="{T}">
 <tileset firstgid="1" name="a" tilewidth="{T}" tileheight="{T}"><image source="../drawable/a.png" width="8" height="8"/></tileset>
 <tileset firstgid="5" name="b" tilewidth="{T}" tileheight="{T}"><image source="../drawable/b.png" width="8" height="8"/></tileset>
"#
    );
    for (name, gids) in layers {
        assert_eq!(gids.len(), (width * height) as usize);
        s.push_str(&format!(
            r#" <layer name="{name}" width="{width}" height="{height}"><data encoding="base64" compression="zlib">{}</data></layer>
"#,
            encode(gids)
        ));
    }
    s.push_str(" <objectgroup name=\"Mapevents\"/>\n</map>\n");
    s
}

/// A 2x2-tile sheet whose pixels differ by tile and position, so flips and
/// offsets show: pixel (x, y) of tile `t` is `[base + 40 t, 60 x, 60 y, alpha]`.
fn sheet(base: u8, alpha: u8) -> RgbaImage {
    RgbaImage::from_fn(2 * T, 2 * T, |x, y| {
        let t = (y / T) * 2 + x / T;
        Rgba([base + 40 * t as u8, 60 * (x % T) as u8, 60 * (y % T) as u8, alpha])
    })
}

fn sheets() -> Tilesheets {
    let mut s = Tilesheets::default();
    s.insert("a.png", sheet(0, 255));
    s.insert("b.png", sheet(10, 128));
    s
}

/// Pixel (x, y) of tile `t` (0-based) of the sheet made by [`sheet`].
fn src(base: u8, alpha: u8, t: u32, x: u32, y: u32) -> Rgba<u8> {
    sheet(base, alpha)[((t % 2) * T + x, (t / 2) * T + y)]
}

fn pixel_hash(img: &RgbaImage) -> String {
    let mut h = Sha256::new();
    h.update(img.width().to_le_bytes());
    h.update(img.height().to_le_bytes());
    h.update(img.as_raw());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// 3x2 map: every drawn layer kind, plus layers the old site does not draw.
fn fixture_map() -> String {
    tmx(
        3,
        2,
        &[
            // File order differs from draw order on purpose.
            ("Above", vec![0, 0, 6, 0, 0, 0]),
            ("Ground", vec![1, 2, 3, 4, 1, 2]),
            ("Objects", vec![0, 5, 0, 0, 0, 0]),
            ("Walkable", vec![4, 4, 4, 4, 4, 4]),
            ("Unknown_layer", vec![4, 4, 4, 4, 4, 4]),
            ("Base", vec![4, 4, 4, 4, 4, 4]),
        ],
    )
}

#[test]
fn rendering_fixture_map_is_deterministic() {
    let map = tmx::parse(&fixture_map()).unwrap();
    let a = render::render_map(&map, &sheets());
    let b = render::render_map(&map, &sheets());
    assert_eq!((a.width(), a.height()), (3 * T, 2 * T));
    assert_eq!(pixel_hash(&a), pixel_hash(&b));
    // Golden hash: changes only when the renderer's output changes (then
    // bump render::RENDER_VERSION so caches are invalidated).
    assert_eq!(pixel_hash(&a), "743c4a0617048310a828eb602d7c9a5d0c8a2b370f8c49d7e6c14cbe6953e9ca");
    // Encoding is deterministic too.
    assert_eq!(render::encode_image(&a).unwrap(), render::encode_image(&b).unwrap());
}

#[test]
fn layers_are_drawn_in_the_old_site_order_and_blended() {
    let map = tmx::parse(&fixture_map()).unwrap();
    let img = render::render_map(&map, &sheets());
    // Cell (0,0): Base (tile 4 of a) is drawn first, then Ground (tile 1)
    // covers it with opaque pixels; Walkable and unknown layers are skipped.
    assert_eq!(img[(1, 2)], src(0, 255, 0, 1, 2));
    // Cell (1,0): Ground tile 2 under Objects gid 5 (tile 0 of b, alpha 128).
    let under = src(0, 255, 1, 3, 1);
    let over = src(10, 128, 0, 3, 1);
    let p = img[(T + 3, 1)];
    assert_eq!(p[3], 255, "half-transparent over opaque stays opaque");
    for c in 0..3 {
        let expected = (over[c] as u32 * 128 + under[c] as u32 * 127 + 127) / 255;
        assert!((p[c] as i32 - expected as i32).abs() <= 1, "channel {c}: {p:?} vs {expected}");
    }
    // Cell (2,0): Above (drawn after Ground) wins over Ground even though it
    // comes first in the file.
    let p = img[(2 * T, 0)];
    assert_ne!(p, src(0, 255, 2, 0, 0), "above must be blended over ground");
}

#[test]
fn flip_bits_mirror_and_transpose_tiles() {
    // One row of five cells, all tile 2 of `a` (gid 2) with different flags.
    let gids = vec![2, 2 | FLIP_H, 2 | FLIP_V, 2 | FLIP_D, 2 | FLIP_H | FLIP_D];
    let map = tmx::parse(&tmx(5, 1, &[("Ground", gids)])).unwrap();
    let img = render::render_map(&map, &sheets());
    let tile = |cell: u32, x: u32, y: u32| img[(cell * T + x, y)];
    let s = |x: u32, y: u32| src(0, 255, 1, x, y);
    let m = T - 1;
    for y in 0..T {
        for x in 0..T {
            assert_eq!(tile(0, x, y), s(x, y), "plain");
            assert_eq!(tile(1, x, y), s(m - x, y), "horizontal");
            assert_eq!(tile(2, x, y), s(x, m - y), "vertical");
            assert_eq!(tile(3, x, y), s(y, x), "diagonal (transpose)");
            // Tiled applies the diagonal flip first, then horizontal: a
            // 90-degree clockwise rotation.
            assert_eq!(tile(4, x, y), s(y, m - x), "diagonal + horizontal");
        }
    }
}

#[test]
fn missing_tilesheet_and_unknown_tiles_are_warnings_and_transparent_holes() {
    // Cell 0: tile of the missing `b.png`; cell 1: past the end of `a.png`
    // (gid 4 is in a's range by firstgid, but a 1x1-tile `a.png` has one
    // tile); cell 2: gid 1, fine.
    let map = tmx::parse(&tmx(3, 1, &[("Ground", vec![5, 4, 1])])).unwrap();
    let mut only_a = Tilesheets::default();
    only_a.insert("a.png", RgbaImage::from_pixel(T, T, Rgba([1, 2, 3, 255])));
    let (img, problems) = render::render_map_checked(&map, &only_a);
    assert_eq!(img[(1, 1)][3], 0, "missing sheet leaves a hole");
    assert_eq!(img[(T + 1, 1)][3], 0, "unknown tile leaves a hole");
    assert_eq!(img[(2 * T + 1, 1)], Rgba([1, 2, 3, 255]));
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems.iter().any(|p| p.contains("b.png")), "{problems:?}");
    // Through render_all the problems become warnings naming the map.
    let dir = Workdir::new();
    let maps = [RawMapFile { id: "holes".into(), xml: tmx(3, 1, &[("Ground", vec![5, 4, 1])]) }];
    std::fs::create_dir_all(dir.drawable()).unwrap();
    RgbaImage::from_pixel(T, T, Rgba([1, 2, 3, 255])).save(dir.drawable().join("a.png")).unwrap();
    let report = render::render_all(&maps, &dir.drawable(), &dir.out(), &dir.cache()).unwrap();
    assert_eq!(report.rendered, ["holes"]);
    assert!(
        report.warnings.iter().any(|w| matches!(w, Warning::MapRender { map, message } if map == "holes" && message.contains("b.png"))),
        "{:?}",
        report.warnings
    );
    // A skipped map reports its warnings again.
    let again = render::render_all(&maps, &dir.drawable(), &dir.out(), &dir.cache()).unwrap();
    assert_eq!(again.skipped, ["holes"]);
    assert_eq!(again.warnings, report.warnings);
}

/// Temp dirs for a render run: `res/drawable`, `out`, `cache`.
struct Workdir(tempfile::TempDir);

impl Workdir {
    fn new() -> Self {
        Workdir(tempfile::tempdir().unwrap())
    }
    fn drawable(&self) -> PathBuf {
        self.0.path().join("res/drawable")
    }
    fn out(&self) -> PathBuf {
        self.0.path().join("out")
    }
    fn cache(&self) -> PathBuf {
        self.0.path().join("cache")
    }
    fn write_sheets(&self, b_base: u8) {
        std::fs::create_dir_all(self.drawable()).unwrap();
        sheet(0, 255).save(self.drawable().join("a.png")).unwrap();
        sheet(b_base, 200).save(self.drawable().join("b.png")).unwrap();
    }
}

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> =
        std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

fn read_images(out: &Path) -> MapImages {
    serde_json::from_str(&std::fs::read_to_string(out.join(render::MAPS_MANIFEST_NAME)).unwrap()).unwrap()
}

/// Two maps declaring both tilesets: `uses_a` draws only from `a.png`,
/// `uses_b` also from `b.png`. `wide` is 100 tiles wide (400 px), so its
/// thumbnail is scaled down.
fn two_maps() -> Vec<RawMapFile> {
    vec![
        RawMapFile { id: "uses_a".into(), xml: tmx(2, 1, &[("Ground", vec![1, 2])]) },
        RawMapFile { id: "uses_b".into(), xml: tmx(2, 1, &[("Ground", vec![1, 2]), ("Objects", vec![5, 0])]) },
        RawMapFile { id: "wide".into(), xml: tmx(100, 1, &[("Ground", vec![3; 100])]) },
    ]
}

#[test]
fn unchanged_map_is_skipped_on_second_run() {
    let dir = Workdir::new();
    dir.write_sheets(10);
    let maps = two_maps();
    let first = render::render_all(&maps, &dir.drawable(), &dir.out(), &dir.cache()).unwrap();
    assert_eq!(first.rendered, ["uses_a", "uses_b", "wide"]);
    assert!(first.skipped.is_empty() && first.warnings.is_empty(), "{:?}", first.warnings);

    let manifest = read_images(&dir.out());
    assert_eq!(manifest, first.manifest);
    let ext = render::IMAGE_EXT;
    for (id, (w, h)) in [("uses_a", (2 * T, T)), ("uses_b", (2 * T, T)), ("wide", (100 * T, T))] {
        let m = &manifest.maps[id];
        assert_eq!((m.width, m.height), (w, h), "{id}");
        assert!(m.file.starts_with(&format!("{id}.")) && m.file.ends_with(&format!(".{ext}")), "{}", m.file);
        assert_eq!(m.thumb, m.file.replace(&format!(".{ext}"), &format!(".thumb.{ext}")));
        let img = image::open(dir.out().join(&m.file)).unwrap();
        assert_eq!((img.width(), img.height()), (w, h));
        let thumb = image::open(dir.out().join(&m.thumb)).unwrap();
        assert!(thumb.width() <= render::THUMB_MAX_WIDTH && thumb.height() >= 1);
    }
    assert_eq!(image::open(dir.out().join(&manifest.maps["wide"].thumb)).unwrap().width(), render::THUMB_MAX_WIDTH);

    let before = files(&dir.out());
    let second = render::render_all(&maps, &dir.drawable(), &dir.out(), &dir.cache()).unwrap();
    assert!(second.rendered.is_empty(), "{:?}", second.rendered);
    assert_eq!(second.skipped, ["uses_a", "uses_b", "wide"]);
    assert_eq!(second.manifest, first.manifest);
    assert_eq!(files(&dir.out()), before);

    // A wiped output dir is refilled from the cache without rendering.
    std::fs::remove_dir_all(dir.out()).unwrap();
    let third = render::render_all(&maps, &dir.drawable(), &dir.out(), &dir.cache()).unwrap();
    assert!(third.rendered.is_empty());
    assert_eq!(files(&dir.out()), before);
}

#[test]
fn changing_one_tilesheet_rerenders_only_dependent_maps() {
    let dir = Workdir::new();
    dir.write_sheets(10);
    let maps = two_maps();
    let first = render::render_all(&maps, &dir.drawable(), &dir.out(), &dir.cache()).unwrap();
    // An unrelated file in the output dir must survive.
    std::fs::write(dir.out().join("other.txt"), "keep").unwrap();

    dir.write_sheets(20); // only b.png changes
    let second = render::render_all(&maps, &dir.drawable(), &dir.out(), &dir.cache()).unwrap();
    assert_eq!(second.rendered, ["uses_b"]);
    assert_eq!(second.skipped, ["uses_a", "wide"]);
    let (old, new) = (&first.manifest.maps["uses_b"], &second.manifest.maps["uses_b"]);
    assert_ne!(old.file, new.file, "new content, new name");
    assert_eq!(first.manifest.maps["uses_a"], second.manifest.maps["uses_a"]);

    // The stale files of the changed map are gone, everything else stays.
    let out = files(&dir.out());
    assert!(!out.contains(&old.file) && !out.contains(&old.thumb), "{out:?}");
    assert!(out.contains(&new.file) && out.contains(&new.thumb));
    assert!(out.contains(&first.manifest.maps["uses_a"].file));
    assert!(out.contains(&"other.txt".to_string()));
    assert_eq!(out.len(), 3 * 2 + 2, "3 maps x (image + thumb) + maps.json + other.txt: {out:?}");
    // The cache holds no stale image either.
    assert!(!files(&dir.cache()).contains(&old.file));
}

#[test]
fn unparsable_map_is_a_warning_and_left_out() {
    let dir = Workdir::new();
    dir.write_sheets(10);
    let mut maps = two_maps();
    maps.push(RawMapFile { id: "broken".into(), xml: "<map".into() });
    let good = maps[0].xml.clone();
    maps.push(RawMapFile { id: "../evil".into(), xml: good });
    let report = render::render_all(&maps, &dir.drawable(), &dir.out(), &dir.cache()).unwrap();
    for bad in ["broken", "../evil"] {
        assert!(!report.manifest.maps.contains_key(bad));
        assert!(report.warnings.iter().any(|w| matches!(w, Warning::MapParse { map, .. } if map == bad)), "{bad}");
    }
    assert_eq!(report.manifest.maps.len(), 3);
    assert!(!dir.0.path().join("evil.png").exists() && files(&dir.out()).len() == 3 * 2 + 1);
}

/// Renders every map of a real checkout given by `DHAYAVAR_GAME_DIR` (into
/// `DHAYAVAR_MAPS_OUT`, default a temp dir; cache next to it) and prints the
/// time, sizes, data quirks and a WebP/PNG comparison. Run in release.
#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn real_maps_render_report() {
    use dhayavar_data_build::load::load_raw;
    use image::codecs::webp::WebPEncoder;
    use image::{ExtendedColorType, ImageEncoder};
    use std::time::Instant;

    let dir = PathBuf::from(std::env::var("DHAYAVAR_GAME_DIR").expect("set DHAYAVAR_GAME_DIR"));
    let base = std::env::var("DHAYAVAR_MAPS_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("dhayavar-maps-report"));
    let (out, cache) = (base.join("maps"), base.join("cache"));
    let raw = load_raw(&dir).expect("real data loads");
    let drawable = dhayavar_data_build::atlas::drawable_dir(&dir);

    // Data quirks the renderer must cope with.
    let (mut flipped, mut dup_layers, mut hidden, mut overlaps, mut max) = (0usize, 0usize, 0usize, 0usize, (0, 0, String::new()));
    for m in &raw.maps {
        let Ok(t) = tmx::parse(&m.xml) else { continue };
        let drawn: Vec<_> =
            t.layers.iter().filter(|l| render::DRAWN_LAYERS.iter().any(|n| l.name.eq_ignore_ascii_case(n))).collect();
        flipped += drawn.iter().flat_map(|l| &l.data).filter(|&&g| g & 0xE000_0000 != 0).count();
        hidden += drawn.iter().filter(|l| !l.visible).count();
        let mut names: Vec<String> = drawn.iter().map(|l| l.name.to_lowercase()).collect();
        let n = names.len();
        names.sort();
        names.dedup();
        dup_layers += n - names.len();
        let mut ts: Vec<_> = t.tilesets.iter().collect();
        ts.sort_by_key(|t| t.first_gid);
        for w in ts.windows(2) {
            let count = (w[0].image_width / w[0].tile_width.max(1)) * (w[0].image_height / w[0].tile_height.max(1));
            if w[0].first_gid + count > w[1].first_gid {
                overlaps += 1;
            }
        }
        if t.width * t.height > max.0 * max.1 {
            max = (t.width, t.height, m.id.clone());
        }
    }
    println!("maps {}, flipped drawn tiles {flipped}, duplicate drawn layer names {dup_layers}, hidden drawn layers {hidden}, overlapping tilesets {overlaps}", raw.maps.len());
    println!("largest map {} ({}x{} tiles)", max.2, max.0, max.1);

    let _ = std::fs::remove_dir_all(&base);
    let start = Instant::now();
    let report = render::render_all(&raw.maps, &drawable, &out, &cache).unwrap();
    let cold = start.elapsed();
    let start = Instant::now();
    let again = render::render_all(&raw.maps, &drawable, &out, &cache).unwrap();
    let warm = start.elapsed();
    println!(
        "cold: {} rendered in {cold:?} on {} threads; warm: {} skipped in {warm:?}",
        report.rendered.len(),
        rayon::current_num_threads(),
        again.skipped.len()
    );
    for w in report.warnings.iter().take(20) {
        println!("warning: {w}");
    }
    println!("{} warnings", report.warnings.len());
    let size = |f: &str| std::fs::metadata(out.join(f)).unwrap().len();
    let (full, thumbs): (u64, u64) =
        report.manifest.maps.values().fold((0, 0), |(a, b), m| (a + size(&m.file), b + size(&m.thumb)));
    println!("total full {full} bytes, thumbs {thumbs} bytes");
    let (big_id, big) = report.manifest.maps.iter().max_by_key(|(_, m)| m.width as u64 * m.height as u64).unwrap();
    println!("largest image {big_id}: {}x{} px, {} bytes", big.width, big.height, size(&big.file));
    let heaviest = report.manifest.maps.iter().max_by_key(|(_, m)| size(&m.file)).unwrap();
    println!("heaviest file {}: {} bytes", heaviest.0, size(&heaviest.1.file));

    // Encoder comparison on three maps of different kinds.
    for id in ["crossglen", "fallhaven_ne", big_id.as_str()] {
        let Some(m) = report.manifest.maps.get(id) else { continue };
        let img = image::open(out.join(&m.file)).unwrap().to_rgba8();
        let mut webp = Vec::new();
        WebPEncoder::new_lossless(&mut webp)
            .write_image(img.as_raw(), img.width(), img.height(), ExtendedColorType::Rgba8)
            .unwrap();
        let t = Instant::now();
        let chosen = render::encode_image(&img).unwrap();
        println!(
            "{id}: {}x{} chosen ({}) {} in {:?}; image-crate lossless webp {}",
            img.width(),
            img.height(),
            render::IMAGE_EXT,
            chosen.len(),
            t.elapsed(),
            webp.len()
        );
    }
}
