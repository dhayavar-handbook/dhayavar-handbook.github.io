//! Parser for the game's Tiled `.tmx` map files.
//!
//! Tile layers are decoded (base64, then zlib) into one `u32` global tile id
//! per cell, row by row, with Tiled's flip bits left in the high bits. Object
//! groups are turned into the typed objects of the model (spawn zones, signs,
//! containers, scripts and exits); links to other records (actors, droplists,
//! target maps) are left empty for the maps stage to fill.

use crate::raw::RawRequirement;
use base64::Engine;
use dhayavar_model::{Container, MapExit, MapRect, Script, Sign, SpawnZone};
use flate2::read::ZlibDecoder;
use roxmltree::Node;
use std::io::Read;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TmxError {
    #[error("invalid XML: {0}")]
    Xml(#[from] roxmltree::Error),
    #[error("root element is `{0}`, expected `map`")]
    NotAMap(String),
    #[error("missing or invalid attribute `{attr}` on <{element}>")]
    Attribute { element: &'static str, attr: &'static str },
    #[error("layer `{layer}`: {message}")]
    Layer { layer: String, message: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tileset {
    pub name: String,
    pub first_gid: u32,
    pub tile_width: u32,
    pub tile_height: u32,
    /// Image path as written (relative to the map file).
    pub image: String,
    pub image_width: u32,
    pub image_height: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub name: String,
    pub visible: bool,
    /// `width * height` global tile ids, row by row; 0 is empty.
    pub data: Vec<u32>,
}

/// A `replace` object: while its requirement holds, the named layers are copied
/// over its rectangle (this is how doors open).
#[derive(Debug, Clone, PartialEq)]
pub struct Replace {
    pub name: String,
    pub rect: MapRect,
    /// `(base layer, source layer)` pairs, for example `("Walkable", "Walkable_1")`.
    pub layer_changes: Vec<(String, String)>,
    /// The `require*` properties as written, `(name, value)`.
    pub require: Vec<(String, String)>,
}

/// A `key` object: while its requirement is not met the game refuses entry to its tiles.
#[derive(Debug, Clone)]
pub struct KeyArea {
    pub rect: MapRect,
    pub name: String,
    /// Object group of the object and that group's `active` property.
    pub group: String,
    pub group_active: bool,
    pub require: RawRequirement,
}

/// A parsed map. Tile data lives here only; the `Dataset` keeps objects.
#[derive(Debug, Clone)]
pub struct TmxMap {
    pub width: u32,
    pub height: u32,
    pub tile_width: u32,
    pub tile_height: u32,
    pub tilesets: Vec<Tileset>,
    pub layers: Vec<Layer>,
    pub spawns: Vec<SpawnZone>,
    pub signs: Vec<Sign>,
    pub containers: Vec<Container>,
    pub scripts: Vec<Script>,
    pub exits: Vec<MapExit>,
    pub replaces: Vec<Replace>,
    pub keys: Vec<KeyArea>,
}

fn num(node: Node, attr: &'static str, element: &'static str) -> Result<u32, TmxError> {
    node.attribute(attr).and_then(|v| v.trim().parse().ok()).ok_or(TmxError::Attribute { element, attr })
}

/// Parses a `.tmx` file. Unknown object types and elements are ignored.
pub fn parse(xml: &str) -> Result<TmxMap, TmxError> {
    let opts = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(xml, opts)?;
    let root = doc.root_element();
    if root.tag_name().name() != "map" {
        return Err(TmxError::NotAMap(root.tag_name().name().to_string()));
    }
    let mut map = TmxMap {
        width: num(root, "width", "map")?,
        height: num(root, "height", "map")?,
        tile_width: num(root, "tilewidth", "map")?,
        tile_height: num(root, "tileheight", "map")?,
        tilesets: Vec::new(),
        layers: Vec::new(),
        spawns: Vec::new(),
        signs: Vec::new(),
        containers: Vec::new(),
        scripts: Vec::new(),
        exits: Vec::new(),
        replaces: Vec::new(),
        keys: Vec::new(),
    };
    for e in root.children().filter(Node::is_element) {
        match e.tag_name().name() {
            "tileset" => map.tilesets.push(tileset(e)?),
            "layer" => {
                let l = layer(e, &map)?;
                map.layers.push(l);
            }
            "objectgroup" => {
                let group = e.attribute("name").unwrap_or_default().to_string();
                let group_active = active(e);
                for o in e.children().filter(|n| n.has_tag_name("object")) {
                    object(o, &mut map, &group, group_active)?;
                }
            }
            _ => {}
        }
    }
    Ok(map)
}

/// A map object that shows a conversation phrase: a script, a sign or a key area.
#[derive(Debug, Clone)]
pub struct PhraseTrigger {
    pub phrase: String,
    /// Object group of the object.
    pub group: String,
    /// The group's `active` property (default true). An inactive group is
    /// switched on by an `activateMapObjectGroup` conversation reward.
    pub group_active: bool,
    /// For key areas: the requirement as written in the map (type defaults to
    /// `questProgress`, negation to false). The game shows the phrase while
    /// the requirement is *not* met.
    pub key: Option<RawRequirement>,
}

/// What the conversation stage needs from a map, read without decoding tile layers.
#[derive(Debug, Clone, Default)]
pub struct ConversationObjects {
    /// Scripts, signs and key areas, in file order.
    pub triggers: Vec<PhraseTrigger>,
    /// Whether each spawn zone is active in a new game (its own `active`
    /// property and its group's), parallel to [`TmxMap::spawns`]. Inactive
    /// zones only spawn through a `spawnAll` reward.
    pub spawn_active: Vec<bool>,
}

/// Java's `Boolean.parseBoolean` on an optional `active` property: absent
/// means active, otherwise only "true" (any case) is.
fn active(node: Node) -> bool {
    property(node, "active").is_none_or(|v| v.eq_ignore_ascii_case("true"))
}

/// Reads the [`ConversationObjects`] of a `.tmx` file.
pub fn conversation_objects(xml: &str) -> Result<ConversationObjects, TmxError> {
    let opts = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(xml, opts)?;
    let root = doc.root_element();
    if root.tag_name().name() != "map" {
        return Err(TmxError::NotAMap(root.tag_name().name().to_string()));
    }
    let mut out = ConversationObjects::default();
    for g in root.children().filter(|n| n.has_tag_name("objectgroup")) {
        let group = g.attribute("name").unwrap_or_default().to_string();
        let group_active = active(g);
        for o in g.children().filter(|n| n.has_tag_name("object")) {
            let name = o.attribute("name").unwrap_or_default();
            let (phrase, key) = match o.attribute("type") {
                // Same match as `parse`, so the list stays parallel to `TmxMap::spawns`.
                Some("spawn") => {
                    out.spawn_active.push(group_active && active(o));
                    continue;
                }
                Some(t) if t.eq_ignore_ascii_case("script") || t.eq_ignore_ascii_case("sign") => (name, None),
                Some(t) if t.eq_ignore_ascii_case("key") => {
                    let requirement = RawRequirement {
                        require_type: property(o, "requireType").unwrap_or("questProgress").to_string(),
                        require_id: property(o, "requireId").map(str::to_string),
                        value: property(o, "requireValue").and_then(|v| v.trim().parse().ok()),
                        negate: Some(property(o, "requireNegation").is_some_and(|v| v.eq_ignore_ascii_case("true"))),
                    };
                    (property(o, "phrase").unwrap_or_default(), Some(requirement))
                }
                _ => continue,
            };
            out.triggers.push(PhraseTrigger { phrase: phrase.to_string(), group: group.clone(), group_active, key });
        }
    }
    Ok(out)
}

fn tileset(e: Node) -> Result<Tileset, TmxError> {
    let image = e
        .children()
        .find(|n| n.has_tag_name("image"))
        .ok_or(TmxError::Attribute { element: "tileset", attr: "image" })?;
    Ok(Tileset {
        name: e.attribute("name").unwrap_or_default().to_string(),
        first_gid: num(e, "firstgid", "tileset")?,
        tile_width: num(e, "tilewidth", "tileset")?,
        tile_height: num(e, "tileheight", "tileset")?,
        image: image.attribute("source").unwrap_or_default().to_string(),
        image_width: num(image, "width", "image")?,
        image_height: num(image, "height", "image")?,
    })
}

fn layer(e: Node, map: &TmxMap) -> Result<Layer, TmxError> {
    let name = e.attribute("name").unwrap_or_default().to_string();
    let fail = |message: String| TmxError::Layer { layer: name.clone(), message };
    let data = e.children().find(|n| n.has_tag_name("data")).ok_or_else(|| fail("no <data>".into()))?;
    if data.attribute("encoding") != Some("base64") || data.attribute("compression") != Some("zlib") {
        return Err(fail("only base64 + zlib layer data is supported".into()));
    }
    let text: String = data.text().unwrap_or_default().chars().filter(|c| !c.is_whitespace()).collect();
    let packed =
        base64::engine::general_purpose::STANDARD.decode(text).map_err(|e| fail(format!("bad base64: {e}")))?;
    let mut bytes = Vec::new();
    ZlibDecoder::new(packed.as_slice()).read_to_end(&mut bytes).map_err(|e| fail(format!("bad zlib data: {e}")))?;
    let expected = map.width as usize * map.height as usize;
    if bytes.len() != expected * 4 {
        return Err(fail(format!("{} bytes of tile data, expected {}", bytes.len(), expected * 4)));
    }
    let data = bytes.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    Ok(Layer { visible: e.attribute("visible") != Some("0"), name, data })
}

fn property<'a>(o: Node<'a, '_>, name: &str) -> Option<&'a str> {
    let props = o.children().find(|n| n.has_tag_name("properties"))?;
    props.children().filter(|n| n.has_tag_name("property")).find(|p| p.attribute("name") == Some(name))?.attribute("value")
}

fn object(o: Node, map: &mut TmxMap, group: &str, group_active: bool) -> Result<(), TmxError> {
    let int = |a: &'static str| -> Result<i32, TmxError> {
        o.attribute(a)
            .and_then(|v| v.trim().parse::<f64>().ok())
            .map(|v| v as i32)
            .ok_or(TmxError::Attribute { element: "object", attr: a })
    };
    let rect = MapRect { x: int("x")?, y: int("y")?, w: int("width")?, h: int("height")? };
    let name = o.attribute("name").unwrap_or_default().to_string();
    let text = |p: &str| property(o, p).unwrap_or_default().to_string();
    match o.attribute("type") {
        Some("spawn") => {
            let group = property(o, "spawngroup").filter(|g| !g.is_empty()).unwrap_or(&name).to_lowercase();
            let quantity = property(o, "quantity").and_then(|q| q.trim().parse().ok()).unwrap_or(1);
            map.spawns.push(SpawnZone { rect, name, spawn_group: group, quantity, actors: Vec::new() });
        }
        Some("sign") => map.signs.push(Sign { rect, name, message: String::new() }),
        Some("container") => map.containers.push(Container { rect, name, droplist: None }),
        Some("script") => map.scripts.push(Script { rect, name, when: text("when") }),
        Some("mapchange") => {
            map.exits.push(MapExit { rect, name, to_map: text("map"), place: text("place"), target: None })
        }
        Some(t) if t.eq_ignore_ascii_case("replace") => {
            let mut layer_changes = Vec::new();
            let mut require = Vec::new();
            let props = o.children().find(|n| n.has_tag_name("properties"));
            for p in props.iter().flat_map(|p| p.children().filter(|n| n.has_tag_name("property"))) {
                let (k, v) = (p.attribute("name").unwrap_or_default(), p.attribute("value").unwrap_or_default());
                if k.len() > 7 && k[..7].eq_ignore_ascii_case("require") {
                    require.push((k.to_string(), v.to_string()));
                } else {
                    layer_changes.push((k.to_string(), v.to_string()));
                }
            }
            map.replaces.push(Replace { name, rect, layer_changes, require });
        }
        Some(t) if t.eq_ignore_ascii_case("key") => {
            let require = RawRequirement {
                require_type: property(o, "requireType").unwrap_or("questProgress").to_string(),
                require_id: property(o, "requireId").map(str::to_string),
                value: property(o, "requireValue").and_then(|v| v.trim().parse().ok()),
                negate: Some(property(o, "requireNegation").is_some_and(|v| v.eq_ignore_ascii_case("true"))),
            };
            map.keys.push(KeyArea { rect, name, group: group.to_string(), group_active, require });
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{write::ZlibEncoder, Compression};
    use std::io::Write;

    const SMITH: &str = include_str!("../tests/fixtures/game/AndorsTrail/res/xml/laerothsmith0.tmx");

    fn encode(gids: &[u32]) -> String {
        let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
        for g in gids {
            z.write_all(&g.to_le_bytes()).unwrap();
        }
        base64::engine::general_purpose::STANDARD.encode(z.finish().unwrap())
    }

    #[test]
    fn parses_layer_data_from_fixture_tmx() {
        let map = parse(SMITH).unwrap();
        assert_eq!((map.width, map.height, map.tile_width, map.tile_height), (10, 9, 32, 32));
        let names: Vec<&str> = map.layers.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Ground", "Objects", "Above", "Walkable"]);
        assert!(map.layers.iter().all(|l| l.data.len() == 90 && l.visible));
        // Ground is fully painted with ids inside the declared tilesets.
        let ground = &map.layers[0].data;
        let last = map.tilesets.last().unwrap();
        assert!(ground.iter().all(|&g| g != 0 && g < last.first_gid + 1000), "{ground:?}");
        assert_eq!(map.tilesets[1].name, "map_border_1");
        assert_eq!(map.tilesets[1].first_gid, 129);
        assert_eq!(map.tilesets[1].image, "../drawable/map_border_1.png");
        assert_eq!((map.tilesets[1].image_width, map.tilesets[1].image_height), (512, 256));
    }

    #[test]
    fn decodes_exact_values_and_keeps_flip_bits() {
        let gids = [1, 2, 0x8000_0003, 0x4000_0000 | 77];
        let xml = format!(
            r#"<?xml version="1.0"?><!DOCTYPE map SYSTEM "https://mapeditor.org/dtd/1.0/map.dtd">
            <map width="2" height="2" tilewidth="32" tileheight="32">
              <layer name="Ground" width="2" height="2"><data encoding="base64" compression="zlib">
                {}
              </data></layer>
              <layer name="Top" width="2" height="2" visible="0"><data encoding="base64" compression="zlib">{}</data></layer>
            </map>"#,
            encode(&gids),
            encode(&[0; 4])
        );
        let map = parse(&xml).unwrap();
        assert_eq!(map.layers[0].data, gids);
        assert!(!map.layers[1].visible);
    }

    #[test]
    fn parses_objects_of_every_kind() {
        let xml = r#"<map width="1" height="1" tilewidth="32" tileheight="32">
          <objectgroup name="Mapevents">
            <object name="south" type="mapchange" x="160" y="256" width="32" height="32"><properties>
              <property name="map" value="island2"/><property name="place" value="north2"/></properties></object>
            <object name="sign_a" type="sign" x="0" y="0" width="32" height="32"/>
            <object name="loot1" type="container" x="32" y="64" width="32" height="32"/>
            <object name="scr" type="script" x="0" y="0" width="64" height="32"><properties>
              <property name="when" value="enter"/></properties></object>
            <object name="rest1" type="rest" x="0" y="0" width="32" height="32"/>
          </objectgroup>
          <objectgroup name="Spawn">
            <object name="Spider_1" type="spawn" x="32" y="96" width="256" height="128"><properties>
              <property name="quantity" value="4"/><property name="spawngroup" value="Spider_Massive"/></properties></object>
            <object name="wolf" type="spawn" x="1" y="2" width="3" height="4"/>
          </objectgroup>
        </map>"#;
        let map = parse(xml).unwrap();
        let exit = &map.exits[0];
        assert_eq!((exit.name.as_str(), exit.to_map.as_str(), exit.place.as_str()), ("south", "island2", "north2"));
        assert_eq!(exit.rect, MapRect { x: 160, y: 256, w: 32, h: 32 });
        assert_eq!(map.signs[0].name, "sign_a");
        assert_eq!(map.containers[0].name, "loot1");
        assert_eq!(map.scripts[0].when, "enter");
        let (a, b) = (&map.spawns[0], &map.spawns[1]);
        assert_eq!((a.name.as_str(), a.spawn_group.as_str(), a.quantity), ("Spider_1", "spider_massive", 4));
        assert_eq!((b.spawn_group.as_str(), b.quantity), ("wolf", 1), "group falls back to the name, quantity to 1");
    }

    #[test]
    fn real_fixture_objects() {
        let map = parse(SMITH).unwrap();
        assert_eq!(map.exits.len(), 1);
        assert_eq!(map.exits[0].to_map, "laerothisland2");
        assert_eq!(map.spawns[0].spawn_group, "spider_massive");
        assert_eq!(map.spawns[0].quantity, 4);
    }

    #[test]
    fn conversation_objects_carry_group_state_key_requirement_and_spawn_activity() {
        let xml = r#"<map width="1" height="1" tilewidth="32" tileheight="32">
          <layer name="L" width="1" height="1"><data encoding="csv">1</data></layer>
          <objectgroup name="Mapevents">
            <object name="scr" type="script" x="0" y="0" width="32" height="32"/>
            <object name="sign_a" type="sign" x="0" y="0" width="32" height="32"/>
            <object name="placed" type="spawn" x="0" y="0" width="32" height="32"/>
            <object name="later" type="spawn" x="0" y="0" width="32" height="32"><properties>
              <property name="active" value="false"/></properties></object>
          </objectgroup>
          <objectgroup name="Spawn2"><properties><property name="active" value="false"/></properties>
            <object name="in_inactive_group" type="spawn" x="0" y="0" width="32" height="32"/>
          </objectgroup>
          <objectgroup name="Objects_0"><properties><property name="active" value="False"/></properties>
            <object name="k1" type="key" x="0" y="0" width="32" height="32"><properties>
              <property name="phrase" value="key_phrase"/><property name="requireId" value="nocmar"/>
              <property name="requireNegation" value="true"/><property name="requireType" value="questProgress"/>
              <property name="requireValue" value="30"/></properties></object>
            <object name="k2" type="key" x="0" y="0" width="32" height="32"><properties>
              <property name="phrase" value="other"/><property name="requireId" value="q"/></properties></object>
          </objectgroup>
        </map>"#;
        // Layers are skipped (this one would not even decode).
        let objects = conversation_objects(xml).unwrap();
        assert_eq!(objects.spawn_active, [true, false, false]);
        let t = &objects.triggers;
        let summary: Vec<(&str, &str, bool, bool)> =
            t.iter().map(|t| (t.phrase.as_str(), t.group.as_str(), t.group_active, t.key.is_some())).collect();
        assert_eq!(
            summary,
            [
                ("scr", "Mapevents", true, false),
                ("sign_a", "Mapevents", true, false),
                ("key_phrase", "Objects_0", false, true),
                ("other", "Objects_0", false, true)
            ]
        );
        let k = t[2].key.as_ref().unwrap();
        assert_eq!(
            (k.require_type.as_str(), k.require_id.as_deref(), k.value, k.negate),
            ("questProgress", Some("nocmar"), Some(30), Some(true))
        );
        // The game's defaults: type questProgress, not negated.
        let k = t[3].key.as_ref().unwrap();
        assert_eq!((k.require_type.as_str(), k.value, k.negate), ("questProgress", None, Some(false)));
    }

    #[test]
    fn bad_input_is_an_error_not_a_panic() {
        assert!(matches!(parse("<nope/>"), Err(TmxError::NotAMap(_))));
        assert!(parse("<map").is_err());
        let bad = r#"<map width="1" height="1" tilewidth="32" tileheight="32">
          <layer name="L" width="1" height="1"><data encoding="base64" compression="zlib">AAAA</data></layer></map>"#;
        assert!(matches!(parse(bad), Err(TmxError::Layer { .. })));
        let csv = r#"<map width="1" height="1" tilewidth="32" tileheight="32">
          <layer name="L" width="1" height="1"><data encoding="csv">1</data></layer></map>"#;
        assert!(matches!(parse(csv), Err(TmxError::Layer { .. })));
    }
}
