//! The icon atlas: every sprite the dataset refers to, cut from the game's
//! sprite sheets and packed into one image, so the app shows icons as CSS
//! background positions of a single file instead of one request per sheet.
//!
//! # Icon ids
//!
//! Items, monsters, NPCs and conditions name their icon as `sheet:index`
//! (`iconID` in the game files), for example `items_weapons:71`. The sheet is
//! `res/drawable/<sheet>.png`, a grid of sprites numbered row by row from 0
//! (as in the old site's `Icon.jsx`). Sprites are 32x32 pixels except on the
//! few big-monster sheets in [`SPRITE_CELLS`]. Item categories carry no icon
//! in the game data.
//!
//! # Layout
//!
//! The atlas is [`ATLAS_COLUMNS`] cells of 32x32 pixels wide. Identical
//! sprites (same size and pixels, even under different ids) share one
//! place. Sprites are placed big ones first, then by id, each at the first
//! free row-major position where it fits, so the layout depends only on the
//! set of icons and their pixels.
//!
//! # Format
//!
//! The atlas is encoded as PNG (best compression, with no filter and with the
//! adaptive filter) and as lossless WebP (the `image` crate's encoder), and
//! the smallest file is written (PNG on a tie); every current browser
//! decodes both. On the real sprites (2026-12-02) unfiltered PNG wins: about
//! 4% under the `image` crate's lossless WebP, whose encoder is simple. The
//! colors of fully transparent pixels are cleared first (invisible noise in
//! the sheets).

use crate::warnings::Warning;
use dhayavar_model::{Dataset, IconCell, IconId, ICON_CELL_PX};
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::codecs::webp::WebPEncoder;
use image::{ExtendedColorType, ImageEncoder, RgbaImage};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Width of the atlas in cells (1024 pixels).
pub const ATLAS_COLUMNS: u16 = dhayavar_model::ATLAS_COLUMNS as u16;

/// Sheets whose sprites are bigger than one cell: (sheet, width, height) in
/// cells. From the old site's `Icon.jsx` (`custom`), plus `monsters_1x2`
/// (320x320 pixels: 10 columns of 32x64 sprites), which it lacked.
pub const SPRITE_CELLS: &[(&str, u8, u8)] = &[
    ("monsters_1x2", 1, 2),
    ("monsters_bosses_2x2", 2, 2),
    ("monsters_cyclops", 2, 3),
    ("monsters_demon1", 2, 2),
    ("monsters_demon2", 2, 2),
    ("monsters_giantbasilisk", 2, 2),
    ("monsters_hydra1", 2, 2),
];

/// Where each icon landed in the written atlas.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AtlasMap {
    /// Top-left cell (column, row) of each packed icon.
    pub cell_of: HashMap<IconId, (u16, u16)>,
    /// Size of each packed icon in cells (1x1 for almost all).
    pub size_of: HashMap<IconId, (u8, u8)>,
    /// File name written in the output directory (`atlas.<hash>.webp` or
    /// `.png`); empty when no icon could be packed (nothing is written).
    pub file: String,
    /// Image size in pixels.
    pub width: u32,
    pub height: u32,
    /// Size of the written file.
    pub bytes: u64,
}

impl AtlasMap {
    /// Records the cells in `Dataset::icons` and the file in `Dataset::atlas`.
    pub fn fill(&self, ds: &mut Dataset) {
        ds.icons = self
            .cell_of
            .iter()
            .map(|(id, &(x, y))| {
                let (w, h) = self.size_of.get(id).copied().unwrap_or((1, 1));
                (id.clone(), IconCell { x, y, w, h })
            })
            .collect();
        ds.atlas = self.file.clone();
    }
}

/// Every icon id the dataset refers to (items, actors, conditions).
pub fn referenced_icons(ds: &Dataset) -> BTreeSet<IconId> {
    let items = ds.items.iter().map(|i| &i.icon);
    let actors = ds.actors.iter().map(|a| &a.icon);
    let conditions = ds.conditions.iter().map(|c| &c.icon);
    items.chain(actors).chain(conditions).flatten().filter(|id| !id.trim().is_empty()).cloned().collect()
}

/// Cuts `icons` from the sheets under `game_dir` (`AndorsTrail/res/drawable`
/// or `res/drawable`) and writes the atlas into `out` (created if missing).
/// Icons that cannot be cut are [`Warning::UnknownIcon`]s; only failing to
/// write the output is an error.
pub fn build(game_dir: &Path, out: &Path, icons: &BTreeSet<IconId>) -> io::Result<(AtlasMap, Vec<Warning>)> {
    let drawable = drawable_dir(game_dir);
    let mut warnings = Vec::new();
    let mut sheets: HashMap<String, Result<RgbaImage, String>> = HashMap::new();

    // Unique sprites by (size, pixels), each with the ids that show it.
    let mut sprites: Vec<Sprite> = Vec::new();
    let mut by_pixels: HashMap<(u8, u8, Vec<u8>), usize> = HashMap::new();
    for id in icons {
        match cut(id, &drawable, &mut sheets) {
            Ok((w, h, pixels)) => {
                let key = (w, h, pixels.into_raw());
                let n = sprites.len();
                let at = *by_pixels.entry(key).or_insert(n);
                if at == n {
                    sprites.push(Sprite { w, h, ids: Vec::new(), first: id.clone() });
                }
                sprites[at].ids.push(id.clone());
            }
            Err(reason) => warnings.push(Warning::UnknownIcon { icon: id.clone(), reason }),
        }
    }
    let pixels: HashMap<usize, Vec<u8>> = by_pixels.into_iter().map(|((_, _, px), i)| (i, px)).collect();

    let mut order: Vec<usize> = (0..sprites.len()).collect();
    order.sort_by(|&a, &b| {
        let (sa, sb) = (&sprites[a], &sprites[b]);
        (sb.h, sb.w).cmp(&(sa.h, sa.w)).then_with(|| sa.first.cmp(&sb.first))
    });
    let mut grid = Grid::default();
    let mut map = AtlasMap::default();
    let mut placed: Vec<(usize, u16, u16)> = Vec::with_capacity(order.len());
    for i in order {
        let s = &sprites[i];
        let (x, y) = grid.place(s.w as u16, s.h as u16);
        placed.push((i, x, y));
        for id in &s.ids {
            map.cell_of.insert(id.clone(), (x, y));
            map.size_of.insert(id.clone(), (s.w, s.h));
        }
    }
    if placed.is_empty() {
        return Ok((map, warnings));
    }

    let cell = ICON_CELL_PX;
    map.width = ATLAS_COLUMNS as u32 * cell;
    map.height = grid.rows.len() as u32 * cell;
    let mut atlas = RgbaImage::new(map.width, map.height);
    for (i, x, y) in placed {
        let s = &sprites[i];
        let sprite = RgbaImage::from_raw(s.w as u32 * cell, s.h as u32 * cell, pixels[&i].clone())
            .expect("sprite buffer matches its size");
        image::imageops::replace(&mut atlas, &sprite, (x as u32 * cell) as i64, (y as u32 * cell) as i64);
    }

    let (bytes, ext) = encode_smaller(&atlas)?;
    fs::create_dir_all(out)?;
    map.file = format!("atlas.{}.{ext}", crate::blob::content_hash(&bytes));
    fs::write(out.join(&map.file), &bytes)?;
    map.bytes = bytes.len() as u64;
    Ok((map, warnings))
}

struct Sprite {
    w: u8,
    h: u8,
    ids: Vec<IconId>,
    /// Smallest id showing this sprite (ids arrive sorted), for the order.
    first: IconId,
}

/// Cell occupancy, [`ATLAS_COLUMNS`] wide, growing downwards.
#[derive(Default)]
struct Grid {
    rows: Vec<[bool; ATLAS_COLUMNS as usize]>,
}

impl Grid {
    fn free(&self, x: u16, y: u16) -> bool {
        self.rows.get(y as usize).is_none_or(|r| !r[x as usize])
    }

    /// First row-major position where a `w` x `h` block fits; marks it.
    fn place(&mut self, w: u16, h: u16) -> (u16, u16) {
        let w = w.min(ATLAS_COLUMNS);
        let mut y = 0u16;
        loop {
            for x in 0..=(ATLAS_COLUMNS - w) {
                if (0..h).all(|dy| (0..w).all(|dx| self.free(x + dx, y + dy))) {
                    while self.rows.len() < (y + h) as usize {
                        self.rows.push([false; ATLAS_COLUMNS as usize]);
                    }
                    for dy in 0..h {
                        for dx in 0..w {
                            self.rows[(y + dy) as usize][(x + dx) as usize] = true;
                        }
                    }
                    return (x, y);
                }
            }
            y += 1;
        }
    }
}

/// The `drawable` directory of a game checkout (`AndorsTrail/res/drawable`
/// or `res/drawable`).
pub fn drawable_dir(game_dir: &Path) -> PathBuf {
    let nested = game_dir.join("AndorsTrail/res/drawable");
    if nested.is_dir() {
        nested
    } else {
        game_dir.join("res/drawable")
    }
}

/// Size of a sheet's sprites in cells.
pub fn sprite_cells(sheet: &str) -> (u8, u8) {
    SPRITE_CELLS.iter().find(|(s, _, _)| *s == sheet).map_or((1, 1), |&(_, w, h)| (w, h))
}

/// The sprite of one icon id: size in cells and pixels.
fn cut(
    id: &str,
    drawable: &Path,
    sheets: &mut HashMap<String, Result<RgbaImage, String>>,
) -> Result<(u8, u8, RgbaImage), String> {
    let (sheet, index) = id.split_once(':').ok_or("not of the form sheet:index")?;
    // Sheet names become file names: allow only what the game uses.
    if sheet.is_empty() || !sheet.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
        return Err(format!("invalid sheet name `{sheet}`"));
    }
    let index: u32 = index.trim().parse().map_err(|_| format!("invalid index `{index}`"))?;
    let img = sheets
        .entry(sheet.to_string())
        .or_insert_with(|| {
            let path = drawable.join(format!("{sheet}.png"));
            image::open(&path).map(|i| i.to_rgba8()).map_err(|e| format!("cannot read {}: {e}", path.display()))
        })
        .as_ref()
        .map_err(Clone::clone)?;
    let (w, h) = sprite_cells(sheet);
    let (sw, sh) = (w as u32 * ICON_CELL_PX, h as u32 * ICON_CELL_PX);
    let (cols, rows) = (img.width() / sw, img.height() / sh);
    if index >= cols * rows {
        return Err(format!("index {index} past the {} sprites of `{sheet}`", cols * rows));
    }
    let (x, y) = (index % cols * sw, index / cols * sh);
    let mut sprite = image::imageops::crop_imm(img, x, y, sw, sh).to_image();
    clear_transparent(&mut sprite);
    Ok((w, h, sprite))
}

/// The atlas as the smallest of PNG (best compression; no filter and
/// adaptive filter, the former wins on the real sprites) and lossless WebP,
/// with its file extension; PNG wins ties. The candidates are encoded in
/// parallel.
fn encode_smaller(img: &RgbaImage) -> io::Result<(Vec<u8>, &'static str)> {
    let (w, h) = img.dimensions();
    let png = |filter| -> io::Result<(Vec<u8>, &'static str)> {
        let mut out = Vec::new();
        PngEncoder::new_with_quality(&mut out, CompressionType::Best, filter)
            .write_image(img.as_raw(), w, h, ExtendedColorType::Rgba8)
            .map_err(io::Error::other)?;
        Ok((out, "png"))
    };
    let webp = || -> io::Result<(Vec<u8>, &'static str)> {
        let mut out = Vec::new();
        WebPEncoder::new_lossless(&mut out)
            .write_image(img.as_raw(), w, h, ExtendedColorType::Rgba8)
            .map_err(io::Error::other)?;
        Ok((out, "webp"))
    };
    let candidates: Vec<io::Result<(Vec<u8>, &'static str)>> = std::thread::scope(|s| {
        let a = s.spawn(|| png(FilterType::NoFilter));
        let b = s.spawn(|| png(FilterType::Adaptive));
        let c = s.spawn(webp);
        [a, b, c].into_iter().map(|t| t.join().expect("encoders do not panic")).collect()
    });
    let mut best: Option<(Vec<u8>, &'static str)> = None;
    for c in candidates {
        let c = c?;
        if best.as_ref().is_none_or(|b| c.0.len() < b.0.len()) {
            best = Some(c);
        }
    }
    Ok(best.expect("three candidates"))
}

/// Clears the color of fully transparent pixels: invisible, but the game
/// sheets leave noise there that costs compressed bytes and keeps otherwise
/// identical sprites apart.
fn clear_transparent(img: &mut RgbaImage) {
    for p in img.pixels_mut() {
        if p.0[3] == 0 {
            p.0 = [0, 0, 0, 0];
        }
    }
}
