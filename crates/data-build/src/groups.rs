//! Grouping of world-map segments for the "Separate maps" panel.
//!
//! The rules live in `groups.toml` (design spec, item 7): the overworld
//! segment, families with level tabs, and single areas. [`assign`] applies
//! them to the segments of `worldmap.xml`.

use crate::warnings::Warning;
use crate::worldmap::{display_name, Segment};
use dhayavar_model::{GroupKind, GroupLevel, MapGroup};
use serde::Deserialize;
use std::collections::HashMap;

/// Name of the group for segments no rule lists.
pub const OTHER_AREAS: &str = "Other areas";
/// Name of the group for the overworld segment.
pub const OVERWORLD: &str = "Overworld";

#[derive(Debug, Clone, Deserialize)]
pub struct LevelConfig {
    pub segment: String,
    /// Tab label.
    pub label: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FamilyConfig {
    pub name: String,
    pub levels: Vec<LevelConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GroupsConfig {
    /// Segment id of the overworld.
    pub overworld: String,
    #[serde(default)]
    pub family: Vec<FamilyConfig>,
    /// Segment ids of single areas.
    #[serde(default)]
    pub areas: Vec<String>,
}

impl GroupsConfig {
    pub fn from_toml(text: &str) -> Result<GroupsConfig, toml::de::Error> {
        toml::from_str(text)
    }

    /// The rules shipped in `crates/data-build/groups.toml`.
    pub fn builtin() -> GroupsConfig {
        Self::from_toml(include_str!("../groups.toml")).expect("groups.toml is valid (checked by a test)")
    }
}

/// Builds the panel entries, in order: Overworld, families (config order),
/// single areas (sorted by name), then "Other areas" for every unlisted
/// segment (file order) with an [`Warning::UnlistedSegment`] each.
/// Level `segment` values are indices into `segments`. A listed segment that
/// is not in the world map gives an [`Warning::UnresolvedRef`] and is skipped.
pub fn assign(segments: &[Segment], config: &GroupsConfig) -> (Vec<MapGroup>, Vec<Warning>) {
    let index: HashMap<&str, u32> = segments.iter().enumerate().map(|(i, s)| (s.id.as_str(), i as u32)).collect();
    let mut used = vec![false; segments.len()];
    let mut warnings = Vec::new();
    let mut groups = Vec::new();

    let mut level = |group: &str, segment: &str, label: String, warnings: &mut Vec<Warning>| -> Option<GroupLevel> {
        match index.get(segment) {
            Some(&i) if !used[i as usize] => {
                used[i as usize] = true;
                Some(GroupLevel { label, segment: i })
            }
            Some(_) => None,
            None => {
                warnings.push(Warning::UnresolvedRef {
                    from_kind: "groups.toml group",
                    from_id: group.to_string(),
                    to_kind: "segment",
                    to_id: segment.to_string(),
                });
                None
            }
        }
    };

    if let Some(l) = level(OVERWORLD, &config.overworld, OVERWORLD.to_string(), &mut warnings) {
        groups.push(MapGroup { name: OVERWORLD.to_string(), kind: GroupKind::Overworld, levels: vec![l] });
    }
    for f in &config.family {
        let levels: Vec<GroupLevel> =
            f.levels.iter().filter_map(|l| level(&f.name, &l.segment, l.label.clone(), &mut warnings)).collect();
        if !levels.is_empty() {
            groups.push(MapGroup { name: f.name.clone(), kind: GroupKind::Family, levels });
        }
    }
    let mut areas: Vec<MapGroup> = config
        .areas
        .iter()
        .filter_map(|id| {
            let name = display_name(id);
            let l = level("single areas", id, name.clone(), &mut warnings)?;
            Some(MapGroup { name, kind: GroupKind::Area, levels: vec![l] })
        })
        .collect();
    areas.sort_by_key(|g| g.name.to_lowercase());
    groups.extend(areas);

    let others: Vec<GroupLevel> = segments
        .iter()
        .enumerate()
        .filter(|(i, _)| !used[*i])
        .map(|(i, s)| {
            warnings.push(Warning::UnlistedSegment { id: s.id.clone() });
            GroupLevel { label: display_name(&s.id), segment: i as u32 }
        })
        .collect();
    if !others.is_empty() {
        groups.push(MapGroup { name: OTHER_AREAS.to_string(), kind: GroupKind::Other, levels: others });
    }
    (groups, warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segs(ids: &[&str]) -> Vec<Segment> {
        ids.iter().map(|id| Segment { id: id.to_string(), x: 0, y: 0, maps: vec![] }).collect()
    }

    fn group<'a>(groups: &'a [MapGroup], name: &str) -> &'a MapGroup {
        groups.iter().find(|g| g.name == name).unwrap_or_else(|| panic!("no group {name}"))
    }

    /// Ids of segments reported as unlisted (the tiny test worlds also lack
    /// most listed segments, which warns separately).
    fn unlisted(warnings: &[Warning]) -> Vec<&str> {
        warnings.iter().filter_map(|w| if let Warning::UnlistedSegment { id } = w { Some(id.as_str()) } else { None }).collect()
    }

    #[test]
    fn builtin_config_parses_and_matches_the_spec() {
        let c = GroupsConfig::builtin();
        assert_eq!(c.overworld, "world1");
        let names: Vec<&str> = c.family.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Undertell", "Ratdom", "Elm Mine", "Lost Mine", "Blackwater", "Island caves"]);
        let counts: Vec<usize> = c.family.iter().map(|f| f.levels.len()).collect();
        assert_eq!(counts, [6, 4, 4, 4, 5, 2]);
        assert_eq!(c.areas.len(), 20);
    }

    #[test]
    fn elm_mine_and_lost_mine_are_separate_groups() {
        let s = segs(&["elmmine", "elmmine2f", "elm4f", "elm5f", "lostmine1", "lostmine2", "lostmine3", "lostmine4"]);
        let (groups, warnings) = assign(&s, &GroupsConfig::builtin());
        assert!(unlisted(&warnings).is_empty(), "{warnings:?}");
        let elm = group(&groups, "Elm Mine");
        let lost = group(&groups, "Lost Mine");
        assert_eq!(elm.kind, GroupKind::Family);
        assert_eq!(elm.levels.iter().map(|l| l.segment).collect::<Vec<_>>(), [0, 1, 2, 3]);
        assert_eq!(lost.levels.iter().map(|l| l.segment).collect::<Vec<_>>(), [4, 5, 6, 7]);
        assert_eq!(lost.levels[0].label, "Level 1");
        assert!(groups.iter().all(|g| g.name != OTHER_AREAS));
    }

    #[test]
    fn unlisted_segment_goes_to_other_with_warning() {
        let s = segs(&["world1", "mystery_cave", "snakecave", "another_one"]);
        let (groups, warnings) = assign(&s, &GroupsConfig::builtin());
        let other = group(&groups, OTHER_AREAS);
        assert_eq!(other.kind, GroupKind::Other);
        assert_eq!(other.levels.iter().map(|l| (l.segment, l.label.as_str())).collect::<Vec<_>>(), [(1, "Mystery cave"), (3, "Another one")]);
        assert_eq!(unlisted(&warnings), ["mystery_cave", "another_one"]);
        // Listed segments are not in Other, and Other comes last.
        assert_eq!(groups.last().unwrap().name, OTHER_AREAS);
        assert_eq!(group(&groups, OVERWORLD).levels[0].segment, 0);
    }

    #[test]
    fn areas_are_a_flat_sorted_list_and_missing_segments_warn() {
        let s = segs(&["snakecave", "arulircave", "bwentry"]);
        let (groups, warnings) = assign(&s, &GroupsConfig::builtin());
        let areas: Vec<&str> = groups.iter().filter(|g| g.kind == GroupKind::Area).map(|g| g.name.as_str()).collect();
        assert_eq!(areas, ["Arulircave", "Snakecave"]);
        assert_eq!(group(&groups, "Blackwater").levels.len(), 1, "only the present level is kept");
        // world1 and the other 22+ listed segments are absent from this tiny world.
        assert!(warnings.iter().any(|w| matches!(w, Warning::UnresolvedRef { to_id, .. } if to_id == "world1")));
    }
}
