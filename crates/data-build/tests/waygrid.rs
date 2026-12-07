use base64::Engine;
use dhayavar_data_build::tmx;
use dhayavar_data_build::waygrid::walk_bitmap;
use flate2::{write::ZlibEncoder, Compression};
use std::io::Write;
use std::path::Path;

/// A layer from rows of `#` (tile id 1) and `.` (tile id 0).
fn layer(name: &str, rows: &[&str]) -> String {
    let (w, h) = (rows[0].len(), rows.len());
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    for c in rows.concat().chars() {
        z.write_all(&u32::from(c == '#').to_le_bytes()).unwrap();
    }
    let data = base64::engine::general_purpose::STANDARD.encode(z.finish().unwrap());
    format!(r#"<layer name="{name}" width="{w}" height="{h}"><data encoding="base64" compression="zlib">{data}</data></layer>"#)
}

fn map(w: usize, h: usize, body: &str) -> tmx::TmxMap {
    tmx::parse(&format!(r#"<map width="{w}" height="{h}" tilewidth="32" tileheight="32">{body}</map>"#)).unwrap()
}

fn replace(name: &str, rect: (i32, i32, i32, i32), props: &str) -> String {
    format!(
        r#"<objectgroup name="Replace"><object name="{name}" type="replace" x="{}" y="{}" width="{}" height="{}"><properties>{props}</properties></object></objectgroup>"#,
        rect.0, rect.1, rect.2, rect.3
    )
}

const QUEST: &str = r#"<property name="requireId" value="q"/><property name="requireType" value="questProgress"/><property name="requireValue" value="1"/>"#;

fn key(group_active: bool, props: &str) -> String {
    format!(
        r#"<objectgroup name="Keys"><properties><property name="active" value="{group_active}"/></properties>
        <object name="k" type="key" x="32" y="0" width="32" height="32"><properties>{props}</properties></object></objectgroup>"#
    )
}

fn walkable_tiles(rows: &[&str]) -> String {
    layer("Walkable", rows)
}

#[test]
fn walkable_layer_tile_ids_above_zero_are_blocked_and_missing_layer_is_all_walkable() {
    let m = map(3, 1, &walkable_tiles(&[".#."]));
    let b = walk_bitmap(&m);
    assert_eq!([b.is_walkable(0, 0), b.is_walkable(1, 0), b.is_walkable(2, 0)], [true, false, true]);
    let none = walk_bitmap(&map(2, 2, &layer("Ground", &["##", "##"])));
    assert!((0..2).all(|x| (0..2).all(|y| none.is_walkable(x, y))));
}

fn door_map(extra: &str) -> tmx::TmxMap {
    // Wall at x=1; Walkable_1 is open there.
    map(3, 1, &format!("{}{}{extra}", walkable_tiles(&[".#."]), layer("Walkable_1", &["..."])))
}

#[test]
fn solved_door_opens_region() {
    let closed = walk_bitmap(&door_map(""));
    assert!(!closed.is_walkable(1, 0));
    let open = walk_bitmap(&door_map(&replace("door", (32, 0, 32, 32), &format!(r#"<property name="Walkable" value="Walkable_1"/>{QUEST}"#))));
    assert!(open.is_walkable(1, 0));
    // The opposite condition is not applied in the solved world.
    let negated = format!(r#"<property name="Walkable" value="Walkable_1"/>{QUEST}<property name="requireNegation" value="true"/>"#);
    assert!(!walk_bitmap(&door_map(&replace("door", (32, 0, 32, 32), &negated))).is_walkable(1, 0));
    // A condition that is not about quests is not met either.
    let item = r#"<property name="Walkable" value="Walkable_1"/><property name="requireType" value="inventoryKeep"/><property name="requireId" value="k"/><property name="requireValue" value="1"/>"#;
    assert!(!walk_bitmap(&door_map(&replace("door", (32, 0, 32, 32), item))).is_walkable(1, 0));
    // No requirement properties: applied, whatever the name.
    let bare = r#"<property name="Walkable" value="Walkable_1"/>"#;
    assert!(walk_bitmap(&door_map(&replace("ratdom_maze:3", (32, 0, 32, 32), bare))).is_walkable(1, 0));
}

#[test]
fn later_swap_wins_over_an_earlier_overlapping_one() {
    let body = format!(
        "{}{}{}{}{}",
        walkable_tiles(&[".#."]),
        layer("Walkable_1", &["..."]),
        layer("Walkable_2", &["###"]),
        replace("a", (32, 0, 32, 32), &format!(r#"<property name="Walkable" value="Walkable_1"/>{QUEST}"#)),
        replace("b", (32, 0, 32, 32), &format!(r#"<property name="Walkable" value="Walkable_2"/>{QUEST}"#)),
    );
    assert!(!walk_bitmap(&map(3, 1, &body)).is_walkable(1, 0));
}

#[test]
fn unmet_key_area_blocks_every_move_into_its_tiles() {
    let unmet = r#"<property name="requireId" value="q"/><property name="requireNegation" value="true"/><property name="requireType" value="questProgress"/><property name="requireValue" value="1"/>"#;
    let m = map(3, 1, &format!("{}{}", walkable_tiles(&["..."]), key(true, unmet)));
    assert_eq!(walk_bitmap(&m).blocked_moves, [(0, 1), (1, 2)]);
    // A key area in a group a script switches blocks as well (conservative).
    let m = map(3, 1, &format!("{}{}", walkable_tiles(&["..."]), key(false, unmet)));
    assert_eq!(walk_bitmap(&m).blocked_moves, [(0, 1), (1, 2)]);
    // A requirement the solved world fulfils blocks nothing.
    let met = map(3, 1, &format!("{}{}", walkable_tiles(&["..."]), key(true, QUEST)));
    assert!(walk_bitmap(&met).blocked_moves.is_empty());
    // Not a quest requirement: not fulfilled, so it blocks.
    let item = r#"<property name="requireType" value="inventoryKeep"/><property name="requireId" value="k"/>"#;
    let m = map(3, 1, &format!("{}{}", walkable_tiles(&["..."]), key(true, item)));
    assert_eq!(walk_bitmap(&m).blocked_moves.len(), 2);
}

#[test]
fn key_area_that_needs_a_stage_the_game_removes_does_not_block() {
    use dhayavar_data_build::waygrid::{walk_bitmap_in, RemovedStages};
    // "Not (stage 1 of q)": the stage is only held while some event runs; the game removes it afterwards.
    let unmet = r#"<property name="requireId" value="q"/><property name="requireNegation" value="true"/><property name="requireType" value="questProgress"/><property name="requireValue" value="1"/>"#;
    let m = map(3, 1, &format!("{}{}", walkable_tiles(&["..."]), key(true, unmet)));
    let mut removed = RemovedStages::new();
    assert_eq!(walk_bitmap_in(&m, true, &removed).blocked_moves, [(0, 1), (1, 2)], "never removed: an invisible wall");
    removed.insert(("other".into(), 1));
    removed.insert(("q".into(), 2));
    assert_eq!(walk_bitmap_in(&m, true, &removed).blocked_moves.len(), 2, "another quest or stage does not count");
    removed.insert(("q".into(), 1));
    assert!(walk_bitmap_in(&m, true, &removed).blocked_moves.is_empty(), "removed: the solved world can enter");
}

fn real_dir() -> std::path::PathBuf {
    let dir = std::env::var("DHAYAVAR_GAME_DIR").expect("set DHAYAVAR_GAME_DIR");
    Path::new(&dir).join("AndorsTrail/res/xml")
}

fn real_map(id: &str) -> tmx::TmxMap {
    tmx::parse(&std::fs::read_to_string(real_dir().join(format!("{id}.tmx"))).unwrap()).unwrap()
}

#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn swap_pair_with_opposite_conditions_uses_w1_rule() {
    let m = real_map("elm_4f_1");
    let b = walk_bitmap(&m);
    let up = m.layers.iter().find(|l| l.name == "Walkable_1").unwrap();
    let down = m.layers.iter().find(|l| l.name == "Walkable_2").unwrap();
    let mut differs = 0;
    // Rect x64 y160 w64 h384 in 32 px tiles.
    for y in 5..17u32 {
        for x in 2..4u32 {
            let i = (y * m.width + x) as usize;
            assert_eq!(b.is_walkable(x, y), up.data[i] == 0, "tile {x},{y} follows height_up");
            differs += (up.data[i] != down.data[i]) as u32;
        }
    }
    assert!(differs > 0, "the pair must differ or the test proves nothing");
}

#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn galmore_height_pairs() {
    // The note's example tiles in `waytogalmore0` (x17-20, y18-19) are not
    // walkable in the solved world, so these pairs come from the key area
    // `stn_nondisplay:51n` (x8-11, y23), whose requirement is negated and so
    // never met, and from walkable tiles outside every unmet key area.
    let m = real_map("waytogalmore0");
    let b = walk_bitmap(&m);
    let idx = |x: u32, y: u32| y * m.width + x;
    let walkable = |(x, y): (u32, u32)| b.is_walkable(x, y);
    let blocked = |p: (u32, u32), q: (u32, u32)| {
        assert!(walkable(p) && walkable(q), "{p:?} and {q:?} must both be walkable for the test to mean anything");
        let (a, c) = (idx(p.0, p.1), idx(q.0, q.1));
        b.blocked_moves.contains(&(a.min(c), a.max(c)))
    };
    // Entering from above, from below, and moving inside the area.
    assert!(blocked((8, 22), (8, 23)));
    assert!(blocked((8, 23), (8, 24)));
    assert!(blocked((9, 23), (10, 23)));
    // Open ground, and a key area whose requirement the solved world meets (`enable_crystal`).
    assert!(!blocked((21, 15), (22, 15)));
    assert!(!blocked((17, 17), (18, 17)));
    assert!(!blocked((28, 12), (29, 12)));
}
