//! Map renderer: draws every `.tmx` map from the game's tilesheets into one
//! image, in parallel, with a cache so unchanged maps are not drawn again.
//!
//! # What is drawn
//!
//! Like the old site's `bin/generateMapImages.js`: the tile layers named
//! (case-insensitively) `base`, `ground`, `objects`, `objects_1`, `above` and
//! `top`, in that order whatever their order in the file ([`DRAWN_LAYERS`]).
//! Other layers (`walkable`, the `light*`/`compass` overlays, the
//! conditional `*_replace` layers) are not drawn, and the `visible` flag is
//! ignored as the old site did. Tiles are composited "source over" (as a
//! canvas does), so half-transparent tiles blend with what is below.
//!
//! Differences from the old renderer, on purpose:
//!
//! * full resolution (one map pixel per sheet pixel; the old images were
//!   scaled from 32 to 12 pixels per tile and saved as lossy JPEG), saved
//!   as lossless PNG (see [`encode_image`] for why not WebP);
//! * Tiled's flip bits ([`FLIP_H`], [`FLIP_V`], [`FLIP_D`]) are applied
//!   (the old renderer found no tileset for a flipped id and left it empty);
//! * a missing tilesheet or unknown tile is a [`Warning::MapRender`] and a
//!   transparent hole, never a crash.
//!
//! A gid resolves to the tileset with the largest `firstgid` not above it
//! (Tiled's rule). The tile's column count comes from the sheet image itself,
//! not from the size written in the map.
//!
//! # Output and cache
//!
//! [`render_all`] writes `<map id>.<hash>.<ext>` and a preview
//! `<map id>.<hash>.thumb.<ext>` (at most [`THUMB_MAX_WIDTH`] pixels wide)
//! per map, plus [`MAPS_MANIFEST_NAME`] ([`MapImages`]). The hash is the
//! first 16 hex digits of the SHA-256 of the full image file.
//!
//! The cache directory keeps the encoded images and an index from map id to
//! a key: the SHA-256 of [`RENDER_VERSION`], the map file and the pixels of
//! every tilesheet the map actually draws from. A map whose key is unchanged
//! is copied from the cache instead of being drawn, so the output directory
//! can be wiped without losing the cache.

use crate::blob::content_hash;
use crate::raw::RawMapFile;
use crate::tmx::{self, Layer, TmxMap};
use crate::warnings::Warning;
use dhayavar_model::{MapImage, MapImages};
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, RgbaImage};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::Path;

/// Tiled's horizontal flip bit.
pub const FLIP_H: u32 = 0x8000_0000;
/// Tiled's vertical flip bit.
pub const FLIP_V: u32 = 0x4000_0000;
/// Tiled's anti-diagonal flip bit (x and y swapped, applied before the others).
pub const FLIP_D: u32 = 0x2000_0000;
/// The tile id without the flip bits (and Tiled's hexagonal rotation bit).
const GID_MASK: u32 = 0x0FFF_FFFF;

/// Tile layers drawn, bottom to top (names compared case-insensitively).
pub const DRAWN_LAYERS: [&str; 6] = ["base", "ground", "objects", "objects_1", "above", "top"];

/// Bump when the rendered pixels or the encoding change: every map is then
/// drawn again.
pub const RENDER_VERSION: u32 = 1;

/// Name of the manifest written into the output directory.
pub const MAPS_MANIFEST_NAME: &str = "maps.json";

/// Extension of the image files (see [`encode_image`]).
pub const IMAGE_EXT: &str = "png";

/// Maximum width of the previews. 160 rather than 320: the map art has tens
/// of thousands of colors, so lossless previews are heavy. On the real maps
/// (2026-12-02) all 1,324 previews take 55 MB at 160 pixels (about 42 KB
/// each) against 210 MB at 320; their render cost is within run-to-run noise
/// (15-25 s for all maps, with or without previews).
pub const THUMB_MAX_WIDTH: u32 = 160;

/// Name of the cache index inside the cache directory.
const CACHE_INDEX: &str = "index.json";

/// Extensions of image files this renderer may have written (current or
/// earlier encoder choices), for removing stale ones.
const IMAGE_EXTS: [&str; 2] = ["webp", "png"];

/// Encodes a map image: lossless PNG, best compression, adaptive filter.
///
/// The spec asked for lossless WebP, but the `image` crate's lossless WebP
/// encoder is simple (no predictor or color transforms) and on real maps
/// (2026-12-02) its files are 1.9x to 2.8x the size of this PNG (crossglen
/// 1,988,902 vs 1,059,743 bytes; fallhaven_ne 1,878,096 vs 719,073;
/// sullengard_apple_farm_east 2,643,462 vs 940,050), so PNG is used. The
/// adaptive filter beats no filter by about 5% on maps. Keep [`IMAGE_EXT`]
/// in step and bump [`RENDER_VERSION`] when changing this.
pub fn encode_image(img: &RgbaImage) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    PngEncoder::new_with_quality(&mut out, CompressionType::Best, FilterType::Adaptive)
        .write_image(img.as_raw(), img.width(), img.height(), ExtendedColorType::Rgba8)
        .map_err(io::Error::other)?;
    Ok(out)
}

/// A tilesheet image and the hash of its pixels.
struct Sheet {
    image: RgbaImage,
    hash: String,
}

impl Sheet {
    fn new(image: RgbaImage) -> Sheet {
        let mut h = Sha256::new();
        h.update(image.width().to_le_bytes());
        h.update(image.height().to_le_bytes());
        h.update(image.as_raw());
        let hash = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        Sheet { image, hash }
    }
}

/// Tilesheet images by file name (`map_wall_1.png`), each either loaded or
/// with the reason it could not be.
#[derive(Default)]
pub struct Tilesheets {
    sheets: HashMap<String, Result<Sheet, String>>,
}

impl Tilesheets {
    /// Adds (or replaces) a sheet.
    pub fn insert(&mut self, name: &str, image: RgbaImage) {
        self.sheets.insert(name.to_string(), Ok(Sheet::new(image)));
    }

    /// Loads the named sheets from `drawable` in parallel. A sheet that is
    /// missing or unreadable is remembered as such (see [`render_map_checked`]).
    pub fn load(drawable: &Path, names: impl IntoIterator<Item = String>) -> Tilesheets {
        let names: Vec<String> = names.into_iter().collect::<BTreeSet<_>>().into_iter().collect();
        let sheets = names
            .into_par_iter()
            .map(|name| {
                let path = drawable.join(&name);
                let sheet = match image::open(&path) {
                    Ok(img) => Ok(Sheet::new(img.to_rgba8())),
                    Err(image::ImageError::IoError(e)) if e.kind() == io::ErrorKind::NotFound => {
                        Err("not found".to_string())
                    }
                    Err(e) => Err(format!("unreadable: {e}")),
                };
                (name, sheet)
            })
            .collect();
        Tilesheets { sheets }
    }

    fn get(&self, name: &str) -> Result<&Sheet, String> {
        match self.sheets.get(name) {
            Some(Ok(s)) => Ok(s),
            Some(Err(e)) => Err(e.clone()),
            None => Err("not loaded".to_string()),
        }
    }

    /// What the cache key records for a sheet: its pixel hash, or that it is
    /// missing (the reason is left out: it may name a temporary path).
    fn fingerprint(&self, name: &str) -> &str {
        self.get_ref(name).map_or("missing", |s| s.hash.as_str())
    }

    fn get_ref(&self, name: &str) -> Option<&Sheet> {
        self.sheets.get(name).and_then(|s| s.as_ref().ok())
    }
}

/// The sheet file name of a tileset's image source (`../drawable/x.png` ->
/// `x.png`). Only plain names are accepted, so a map cannot point outside the
/// drawable directory.
pub fn sheet_name(source: &str) -> Option<&str> {
    let name = source.rsplit(['/', '\\']).next()?;
    let ok = !name.is_empty()
        && !name.starts_with('.')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.');
    ok.then_some(name)
}

/// A tileset of one map, resolved against the loaded sheets.
struct Source<'a> {
    first_gid: u32,
    /// Sheet file name, or the image source as written when it is not a plain name.
    name: String,
    sheet: Result<&'a RgbaImage, String>,
    tile_w: u32,
    tile_h: u32,
    columns: u32,
    count: u32,
}

/// The tilesets of `map`, sorted by first gid (stable, so a later duplicate
/// firstgid wins as the last match).
fn sources<'a>(map: &TmxMap, sheets: &'a Tilesheets) -> Vec<Source<'a>> {
    let mut v: Vec<Source<'a>> = map
        .tilesets
        .iter()
        .map(|t| {
            let (name, sheet) = match sheet_name(&t.image) {
                Some(n) => (n.to_string(), sheets.get(n).map(|s| &s.image)),
                None => (t.image.clone(), Err("not a plain file name".to_string())),
            };
            let (columns, count) = match &sheet {
                Ok(img) if t.tile_width > 0 && t.tile_height > 0 => {
                    let c = img.width() / t.tile_width;
                    (c, c * (img.height() / t.tile_height))
                }
                _ => (0, 0),
            };
            Source { first_gid: t.first_gid, name, sheet, tile_w: t.tile_width, tile_h: t.tile_height, columns, count }
        })
        .collect();
    v.sort_by_key(|s| s.first_gid);
    v
}

/// The tileset holding `gid` (flip bits already removed).
fn find<'s, 'a>(sources: &'s [Source<'a>], gid: u32) -> Option<&'s Source<'a>> {
    let n = sources.partition_point(|s| s.first_gid <= gid);
    n.checked_sub(1).map(|i| &sources[i])
}

/// The drawn layers of `map`, bottom to top.
fn drawn_layers(map: &TmxMap) -> Vec<&Layer> {
    DRAWN_LAYERS
        .iter()
        .flat_map(|name| map.layers.iter().filter(move |l| l.name.eq_ignore_ascii_case(name)))
        .collect()
}

/// Names of the tilesheets `map` actually draws from (not just declares).
pub fn used_sheets(map: &TmxMap) -> BTreeSet<String> {
    let empty = Tilesheets::default();
    let sources = sources(map, &empty);
    let mut used = HashSet::new();
    for layer in drawn_layers(map) {
        for &gid in &layer.data {
            let gid = gid & GID_MASK;
            if gid == 0 {
                continue;
            }
            if let Some(s) = find(&sources, gid) {
                used.insert(s.name.as_str());
            }
        }
    }
    used.into_iter().map(str::to_string).collect()
}

/// Renders `map`; tiles that cannot be drawn are left transparent (see
/// [`render_map_checked`] for the list of problems).
pub fn render_map(map: &TmxMap, sheets: &Tilesheets) -> RgbaImage {
    render_map_checked(map, sheets).0
}

/// Renders `map` and lists what could not be drawn, one line per kind of
/// problem with the number of tiles it left transparent.
pub fn render_map_checked(map: &TmxMap, sheets: &Tilesheets) -> (RgbaImage, Vec<String>) {
    let (tw, th) = (map.tile_width, map.tile_height);
    let mut img = RgbaImage::new(map.width * tw, map.height * th);
    let sources = sources(map, sheets);
    let mut problems: BTreeMap<String, usize> = BTreeMap::new();
    for layer in drawn_layers(map) {
        for (i, &raw) in layer.data.iter().enumerate() {
            let gid = raw & GID_MASK;
            if gid == 0 {
                continue;
            }
            let Some(src) = find(&sources, gid) else {
                *problems.entry(format!("tile id {gid} is in no tileset")).or_default() += 1;
                continue;
            };
            let sheet = match &src.sheet {
                Ok(s) => *s,
                Err(reason) => {
                    *problems.entry(format!("tilesheet `{}` is missing ({reason})", src.name)).or_default() += 1;
                    continue;
                }
            };
            let local = gid - src.first_gid;
            if local >= src.count {
                let p = format!("tile {local} is past the end of `{}` ({} tiles)", src.name, src.count);
                *problems.entry(p).or_default() += 1;
                continue;
            }
            let (cx, cy) = (i as u32 % map.width, i as u32 / map.width);
            let (sx, sy) = (local % src.columns * src.tile_w, local / src.columns * src.tile_h);
            draw_tile(&mut img, sheet, (sx, sy), (src.tile_w, src.tile_h), (cx * tw, (cy + 1) * th), raw & !GID_MASK);
        }
    }
    let problems = problems.into_iter().map(|(p, n)| format!("{p}: {n} tiles left transparent")).collect();
    (img, problems)
}

/// Draws one tile with its bottom-left corner at `bottom_left` (Tiled anchors
/// tiles there), clipped to the image.
fn draw_tile(
    dst: &mut RgbaImage,
    sheet: &RgbaImage,
    (sx, sy): (u32, u32),
    (tw, th): (u32, u32),
    (left, bottom): (u32, u32),
    flags: u32,
) {
    let diagonal = flags & FLIP_D != 0;
    // Size of the tile as drawn (a diagonal flip swaps the sides).
    let (dw, dh) = if diagonal { (th, tw) } else { (tw, th) };
    let top = bottom as i64 - dh as i64;
    let (width, height) = (dst.width() as i64, dst.height() as i64);
    let x_end = (left as i64 + dw as i64).min(width);
    if left as i64 >= width {
        return;
    }
    let cols = (x_end - left as i64) as u32;
    let sheet_w = sheet.width() as usize;
    let src = sheet.as_raw();
    let dst_w = dst.width() as usize;
    let out = &mut **dst;
    for y in 0..dh {
        let dy = top + y as i64;
        if dy < 0 || dy >= height {
            continue;
        }
        let row = dy as usize * dst_w + left as usize;
        let drow = &mut out[row * 4..(row + cols as usize) * 4];
        if flags & (FLIP_H | FLIP_V | FLIP_D) == 0 {
            // Fast path: whole source row, no per-pixel coordinates.
            let s = (sy + y) as usize * sheet_w + sx as usize;
            blend_row(drow, &src[s * 4..(s + cols as usize) * 4]);
            continue;
        }
        for x in 0..cols {
            // Undo the flips: vertical, then horizontal, then the diagonal.
            let (mut fx, mut fy) = (x, y);
            if flags & FLIP_V != 0 {
                fy = dh - 1 - fy;
            }
            if flags & FLIP_H != 0 {
                fx = dw - 1 - fx;
            }
            if diagonal {
                (fx, fy) = (fy, fx);
            }
            let s = (sy + fy) as usize * sheet_w + (sx + fx) as usize;
            let d = x as usize * 4;
            blend(&mut drow[d..d + 4], &src[s * 4..s * 4 + 4]);
        }
    }
}

fn blend_row(dst: &mut [u8], src: &[u8]) {
    for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        blend(d, s);
    }
}

/// "Source over" on straight-alpha RGBA8, in integers (deterministic).
#[inline]
fn blend(d: &mut [u8], s: &[u8]) {
    let sa = s[3] as u32;
    if sa == 0 {
        return;
    }
    if sa == 255 || d[3] == 0 {
        d.copy_from_slice(s);
        return;
    }
    // Weights scaled by 255: source sa*255, destination da*(255-sa).
    let ws = sa * 255;
    let wd = d[3] as u32 * (255 - sa);
    let total = ws + wd;
    for c in 0..3 {
        d[c] = ((s[c] as u32 * ws + d[c] as u32 * wd + total / 2) / total) as u8;
    }
    d[3] = ((total + 127) / 255) as u8;
}

/// The preview: the image scaled to at most [`THUMB_MAX_WIDTH`] wide.
fn thumbnail(img: &RgbaImage) -> RgbaImage {
    if img.width() <= THUMB_MAX_WIDTH {
        return img.clone();
    }
    let h = ((img.height() as u64 * THUMB_MAX_WIDTH as u64 + img.width() as u64 / 2) / img.width() as u64).max(1);
    image::imageops::resize(img, THUMB_MAX_WIDTH, h as u32, image::imageops::FilterType::Triangle)
}

/// What [`render_all`] did.
#[derive(Debug, Clone, Default)]
pub struct RenderReport {
    /// What was written as [`MAPS_MANIFEST_NAME`].
    pub manifest: MapImages,
    /// Ids of the maps drawn in this run, sorted.
    pub rendered: Vec<String>,
    /// Ids of the maps taken from the cache, sorted.
    pub skipped: Vec<String>,
    /// Maps that failed to parse, and problems drawing maps (also repeated
    /// for maps taken from the cache), sorted by map id.
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct CacheEntry {
    key: String,
    image: MapImage,
    problems: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct CacheIndex {
    maps: BTreeMap<String, CacheEntry>,
}

/// The cache key of a map (see the module docs).
fn cache_key(xml: &str, map: &TmxMap, sheets: &Tilesheets) -> String {
    let mut h = Sha256::new();
    h.update(format!("render v{RENDER_VERSION} {IMAGE_EXT} thumb {THUMB_MAX_WIDTH}\n"));
    h.update((xml.len() as u64).to_le_bytes());
    h.update(xml.as_bytes());
    for name in used_sheets(map) {
        h.update(format!("\n{name} {}", sheets.fingerprint(&name)));
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The map id of a file written by this renderer, if `file` is one.
fn image_file_id(file: &str) -> Option<&str> {
    let ext = file.rsplit('.').next()?;
    if !IMAGE_EXTS.contains(&ext) {
        return None;
    }
    file.split_once('.').map(|(id, _)| id)
}

/// Renders every map into `out` (created if missing) with the tilesheets of
/// `drawable`, reusing the cache in `cache_dir`, and writes
/// [`MAPS_MANIFEST_NAME`] (without a game commit; see [`write_manifest`]).
///
/// In `out`, only image files of the maps in `maps` that are no longer
/// current are removed; files of other maps and other files are left alone.
/// A map that fails to parse, or whose id is not a plain name (`[A-Za-z0-9_-]`),
/// is a [`Warning::MapParse`] and is left out.
pub fn render_all(maps: &[RawMapFile], drawable: &Path, out: &Path, cache_dir: &Path) -> io::Result<RenderReport> {
    fs::create_dir_all(out)?;
    fs::create_dir_all(cache_dir)?;
    let index: CacheIndex = fs::read_to_string(cache_dir.join(CACHE_INDEX))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    let parsed: Vec<(&RawMapFile, Result<TmxMap, String>)> = maps
        .par_iter()
        .map(|m| {
            // Ids become file names: allow only what the game uses.
            let id_ok = !m.id.is_empty() && m.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
            let map = if id_ok { tmx::parse(&m.xml).map_err(|e| e.to_string()) } else { Err("invalid map id".into()) };
            (m, map)
        })
        .collect();
    let names = parsed.iter().filter_map(|(_, p)| p.as_ref().ok()).flat_map(used_sheets);
    let sheets = Tilesheets::load(drawable, names);

    let mut report = RenderReport::default();
    let results: Vec<io::Result<(String, CacheEntry, bool)>> = parsed
        .par_iter()
        .filter_map(|(raw, map)| map.as_ref().ok().map(|m| (raw, m)))
        .map(|(raw, map)| {
            let key = cache_key(&raw.xml, map, &sheets);
            if let Some(e) = index.maps.get(&raw.id) {
                let cached = |f: &str| cache_dir.join(f).is_file();
                if e.key == key && cached(&e.image.file) && cached(&e.image.thumb) {
                    return Ok((raw.id.clone(), e.clone(), false));
                }
            }
            let (img, problems) = render_map_checked(map, &sheets);
            let bytes = encode_image(&img)?;
            let thumb = encode_image(&thumbnail(&img))?;
            let hash = content_hash(&bytes);
            let image = MapImage {
                file: format!("{}.{hash}.{IMAGE_EXT}", raw.id),
                thumb: format!("{}.{hash}.thumb.{IMAGE_EXT}", raw.id),
                width: img.width(),
                height: img.height(),
            };
            fs::write(cache_dir.join(&image.file), &bytes)?;
            fs::write(cache_dir.join(&image.thumb), &thumb)?;
            Ok((raw.id.clone(), CacheEntry { key, image, problems }, true))
        })
        .collect();

    let mut new_index = CacheIndex::default();
    for r in results {
        let (id, entry, rendered) = r?;
        if rendered { &mut report.rendered } else { &mut report.skipped }.push(id.clone());
        new_index.maps.insert(id, entry);
    }
    for (raw, map) in &parsed {
        if let Err(message) = map {
            report.warnings.push(Warning::MapParse { map: raw.id.clone(), message: message.clone() });
        }
    }
    for (id, e) in &new_index.maps {
        report.warnings.extend(e.problems.iter().map(|p| Warning::MapRender { map: id.clone(), message: p.clone() }));
    }
    report.rendered.sort();
    report.skipped.sort();
    report.warnings.sort_by_key(|w| match w {
        Warning::MapParse { map, .. } | Warning::MapRender { map, .. } => map.clone(),
        _ => String::new(),
    });

    let current: HashSet<&str> =
        new_index.maps.values().flat_map(|e| [e.image.file.as_str(), e.image.thumb.as_str()]).collect();
    // Cache: keep only the current images.
    remove_stale(cache_dir, &current, |_| true)?;
    // Output: copy in what is missing, drop stale images of these maps only.
    let ids: HashSet<&str> = maps.iter().map(|m| m.id.as_str()).collect();
    remove_stale(out, &current, |id| ids.contains(id))?;
    for e in new_index.maps.values() {
        for f in [&e.image.file, &e.image.thumb] {
            let (from, to) = (cache_dir.join(f), out.join(f));
            let same = match (fs::metadata(&from), fs::metadata(&to)) {
                (Ok(a), Ok(b)) => a.len() == b.len(),
                _ => false,
            };
            if !same {
                fs::copy(&from, &to)?;
            }
        }
    }

    let json = serde_json::to_string_pretty(&new_index).map_err(io::Error::other)?;
    fs::write(cache_dir.join(CACHE_INDEX), json)?;
    report.manifest =
        MapImages { game_commit: None, maps: new_index.maps.into_iter().map(|(id, e)| (id, e.image)).collect() };
    write_manifest(out, &report.manifest)?;
    Ok(report)
}

/// Removes image files in `dir` that are not `current` and whose map id
/// passes `owned`.
fn remove_stale(dir: &Path, current: &HashSet<&str>, owned: impl Fn(&str) -> bool) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if let Some(id) = image_file_id(name) {
            if owned(id) && !current.contains(name) && entry.file_type()?.is_file() {
                fs::remove_file(entry.path())?;
            }
        }
    }
    Ok(())
}

/// Writes `manifest` as [`MAPS_MANIFEST_NAME`] into `out`.
pub fn write_manifest(out: &Path, manifest: &MapImages) -> io::Result<()> {
    let json = serde_json::to_string_pretty(manifest).map_err(io::Error::other)?;
    fs::write(out.join(MAPS_MANIFEST_NAME), json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheet_names_are_plain_file_names() {
        assert_eq!(sheet_name("../drawable/map_wall_1.png"), Some("map_wall_1.png"));
        assert_eq!(sheet_name("map.png"), Some("map.png"));
        assert_eq!(sheet_name("..\\x\\a b.png"), None);
        assert_eq!(sheet_name("../drawable/.."), None);
        assert_eq!(sheet_name("../drawable/"), None);
    }

    #[test]
    fn image_files_are_told_apart_from_other_files() {
        assert_eq!(image_file_id("crossglen.0123.webp"), Some("crossglen"));
        assert_eq!(image_file_id("crossglen.0123.thumb.png"), Some("crossglen"));
        assert_eq!(image_file_id("maps.json"), None);
        assert_eq!(image_file_id("index.json"), None);
    }

    #[test]
    fn blending_half_transparent_over_transparent_keeps_the_source() {
        let mut d = [0, 0, 0, 0];
        blend(&mut d, &[10, 20, 30, 128]);
        assert_eq!(d, [10, 20, 30, 128]);
        let mut d = [200, 200, 200, 255];
        blend(&mut d, &[0, 0, 0, 0]);
        assert_eq!(d, [200, 200, 200, 255]);
    }
}
