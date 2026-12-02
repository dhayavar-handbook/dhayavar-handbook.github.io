//! Parser for `worldmap.xml`: segments of the world map and the maps in them.

use roxmltree::Node;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum WorldmapError {
    #[error("invalid XML: {0}")]
    Xml(#[from] roxmltree::Error),
    #[error("<{element}> `{id}` has a missing or invalid `{attr}`")]
    Attribute { element: &'static str, id: String, attr: &'static str },
}

/// A map placed in a segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedMap {
    pub id: String,
    pub x: i32,
    pub y: i32,
}

/// A `<segment>` of the world map, with maps in file order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub maps: Vec<PlacedMap>,
}

/// Parses `worldmap.xml`. Other elements (`<namedarea>`) are ignored.
pub fn parse(xml: &str) -> Result<Vec<Segment>, WorldmapError> {
    let doc = roxmltree::Document::parse(xml)?;
    doc.root_element().children().filter(|n| n.has_tag_name("segment")).map(segment).collect()
}

fn coord(n: Node, attr: &'static str, element: &'static str, id: &str) -> Result<i32, WorldmapError> {
    n.attribute(attr)
        .and_then(|v| v.trim().parse().ok())
        .ok_or_else(|| WorldmapError::Attribute { element, id: id.to_string(), attr })
}

fn segment(n: Node) -> Result<Segment, WorldmapError> {
    let id = n.attribute("id").unwrap_or_default().to_string();
    let maps = n
        .children()
        .filter(|m| m.has_tag_name("map"))
        .map(|m| {
            let map_id = m.attribute("id").unwrap_or_default().to_string();
            Ok(PlacedMap { x: coord(m, "x", "map", &map_id)?, y: coord(m, "y", "map", &map_id)?, id: map_id })
        })
        .collect::<Result<Vec<_>, WorldmapError>>()?;
    Ok(Segment { x: coord(n, "x", "segment", &id)?, y: coord(n, "y", "segment", &id)?, id, maps })
}

/// A readable name from an id: `waytobrimhavencave` -> `Waytobrimhavencave`,
/// `laeroth_caves` -> `Laeroth caves`.
pub fn display_name(id: &str) -> String {
    let spaced = id.replace('_', " ");
    let mut chars = spaced.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../tests/fixtures/game/AndorsTrail/res/xml/worldmap.xml");

    #[test]
    fn parses_segments_with_positions() {
        let segs = parse(FIXTURE).unwrap();
        assert_eq!(segs.len(), 1);
        let s = &segs[0];
        assert_eq!((s.id.as_str(), s.x, s.y), ("undertell_floor1", 146, -9));
        assert_eq!(s.maps.len(), 16);
        assert_eq!(s.maps[0], PlacedMap { id: "undertell_00".into(), x: 168, y: 2 });
    }

    #[test]
    fn ignores_named_areas_and_rejects_bad_coordinates() {
        let ok = r#"<worldmap><segment id="a" x="1" y="2"><namedarea id="n" name="N"/><map id="m" x="3" y="4"/></segment></worldmap>"#;
        assert_eq!(parse(ok).unwrap()[0].maps.len(), 1);
        let bad = r#"<worldmap><segment id="a" x="1" y="2"><map id="m" x="three" y="4"/></segment></worldmap>"#;
        assert!(matches!(parse(bad), Err(WorldmapError::Attribute { attr: "x", .. })));
    }

    #[test]
    fn display_names_are_readable() {
        assert_eq!(display_name("laeroth_caves"), "Laeroth caves");
        assert_eq!(display_name(""), "");
    }
}
