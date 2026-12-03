//! Game icons: one cell of the shared atlas image, drawn as a CSS background.
//!
//! The atlas is a single PNG, so hundreds of icons cost one request. Each
//! icon is an empty `<span>` positioned over the atlas; the text of a table
//! or page paints first and the sprites fill in when the image arrives.

use crate::data::use_dataset;
use dhayavar_model::{IconCell, IconId, ATLAS_COLUMNS, ICON_CELL_PX};
use leptos::prelude::*;

/// Pixel geometry of an icon drawn with `size` px per atlas cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconBox {
    pub width: u32,
    pub height: u32,
    /// Offset of the icon inside the scaled atlas.
    pub bg_x: u32,
    pub bg_y: u32,
    /// Width of the whole scaled atlas (the height follows the aspect ratio).
    pub bg_width: u32,
}

pub fn icon_box(cell: IconCell, size: u32) -> IconBox {
    IconBox {
        width: u32::from(cell.w) * size,
        height: u32::from(cell.h) * size,
        bg_x: u32::from(cell.x) * size,
        bg_y: u32::from(cell.y) * size,
        bg_width: ATLAS_COLUMNS * size,
    }
}

/// `/data/<file>` for an atlas file name, or `None` if the name holds
/// anything but letters, digits, `.`, `_` and `-` (it ends up inside a CSS
/// `url(...)`, so nothing else is let through).
pub fn atlas_url(file: &str) -> Option<String> {
    let safe = !file.is_empty()
        && file
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        && !file.starts_with('.');
    safe.then(|| format!("/data/{file}"))
}

/// One icon. `id` is the game icon id (`Item::icon`, `Actor::icon`); an icon
/// that is unset, missing from the atlas, or not loaded yet shows as an empty
/// box of the same size, so rows do not shift when sprites arrive. `size` is
/// the edge of one cell in px (32 is the pixel-exact size). Icons are
/// decorative unless `label` is given.
#[component]
pub fn Icon(
    #[prop(into)] id: Option<IconId>,
    #[prop(default = ICON_CELL_PX)] size: u32,
    #[prop(optional, into)] label: Option<String>,
) -> impl IntoView {
    let dataset = use_dataset();
    let style = move || {
        let found = id.as_ref().and_then(|id| {
            let ds = dataset.get()?.ok()?;
            let cell = *ds.icons.get(id)?;
            Some((cell, atlas_url(&ds.atlas)?))
        });
        match found {
            Some((cell, url)) => {
                let b = icon_box(cell, size);
                format!(
                    "width:{}px;height:{}px;background-image:url({url});background-position:-{}px -{}px;background-size:{}px auto",
                    b.width, b.height, b.bg_x, b.bg_y, b.bg_width
                )
            }
            None => format!("width:{size}px;height:{size}px"),
        }
    };
    let (role, aria_label, hidden) = match &label {
        Some(l) => (Some("img"), Some(l.clone()), None),
        None => (None, None, Some("true")),
    };
    view! { <span class="icon" role=role aria-label=aria_label aria-hidden=hidden style=style></span> }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: IconCell = IconCell {
        x: 2,
        y: 1,
        w: 1,
        h: 1,
    };

    #[test]
    fn a_one_cell_icon_at_native_size_sits_at_its_cell() {
        assert_eq!(
            icon_box(ONE, ICON_CELL_PX),
            IconBox {
                width: 32,
                height: 32,
                bg_x: 64,
                bg_y: 32,
                bg_width: 1024
            }
        );
    }

    #[test]
    fn scaling_scales_the_box_the_offset_and_the_atlas_together() {
        assert_eq!(
            icon_box(ONE, 48),
            IconBox {
                width: 48,
                height: 48,
                bg_x: 96,
                bg_y: 48,
                bg_width: 1536
            }
        );
        assert_eq!(
            icon_box(ONE, 16),
            IconBox {
                width: 16,
                height: 16,
                bg_x: 32,
                bg_y: 16,
                bg_width: 512
            }
        );
    }

    #[test]
    fn big_sprites_span_several_cells() {
        let cyclops = IconCell {
            x: 4,
            y: 10,
            w: 2,
            h: 3,
        };
        let b = icon_box(cyclops, 32);
        assert_eq!((b.width, b.height), (64, 96));
        assert_eq!((b.bg_x, b.bg_y), (128, 320));
    }

    #[test]
    fn atlas_urls_are_absolute_and_only_for_safe_names() {
        assert_eq!(
            atlas_url("atlas.d60cfa5eedb02ef3.png").as_deref(),
            Some("/data/atlas.d60cfa5eedb02ef3.png")
        );
        for bad in [
            "",
            "a b.png",
            "x);background:url(evil",
            "../x.png",
            "a/b.png",
            "q\"q",
            "a'b",
        ] {
            assert_eq!(atlas_url(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_atlas_is_32_cells_wide() {
        assert_eq!(ATLAS_COLUMNS, 32);
    }
}
