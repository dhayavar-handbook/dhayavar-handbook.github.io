//! The Wayfinder's state as it lives in the address: start, end and blocked
//! edges, as `?start=<map>:<x>,<y>&end=<map>:<x>,<y>&blocked=<id>,<id>`.
//! Map ids are plain (`a-z0-9_`), so nothing is percent-encoded.

/// A tile picked on a map.
pub type Spot = (String, u32, u32);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WayQuery {
    pub start: Option<Spot>,
    pub end: Option<Spot>,
    /// Blocked edge ids, sorted and without duplicates.
    pub blocked: Vec<u32>,
}

fn parse_spot(value: &str) -> Option<Spot> {
    let (map, tile) = value.rsplit_once(':')?;
    let (x, y) = tile.split_once(',')?;
    (!map.is_empty()).then_some((map.to_string(), x.parse().ok()?, y.parse().ok()?))
}

fn spot_text((map, x, y): &Spot) -> String {
    format!("{map}:{x},{y}")
}

impl WayQuery {
    /// Reads a query string (with or without the `?`). Parts that do not parse
    /// are dropped, each with a note.
    pub fn from_search(search: &str) -> (WayQuery, Vec<String>) {
        let mut q = WayQuery::default();
        let mut notes = Vec::new();
        for pair in search.trim_start_matches('?').split('&').filter(|p| !p.is_empty()) {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            match key {
                "start" | "end" => match parse_spot(value) {
                    Some(spot) if key == "start" => q.start = Some(spot),
                    Some(spot) => q.end = Some(spot),
                    None => notes.push(format!("Ignored the {key} \"{value}\": it is not a map and tile.")),
                },
                "blocked" => {
                    for id in value.split(',').filter(|s| !s.is_empty()) {
                        match id.parse() {
                            Ok(id) => q.blocked.push(id),
                            Err(_) => notes.push(format!("Ignored the blocked step \"{id}\": it is not a number.")),
                        }
                    }
                }
                _ => {}
            }
        }
        q.blocked.sort_unstable();
        q.blocked.dedup();
        (q, notes)
    }

    /// Drops what the data does not know: `map_size(id)` gives a map's size in
    /// tiles (`None` for an unknown map); edge ids at or above `edge_count`
    /// are stale. Each dropped part adds a note.
    pub fn sanitize(mut self, map_size: impl Fn(&str) -> Option<(u32, u32)>, edge_count: u32) -> (WayQuery, Vec<String>) {
        let mut notes = Vec::new();
        for (name, slot) in [("start", &mut self.start), ("end", &mut self.end)] {
            let Some((map, x, y)) = slot.clone() else { continue };
            match map_size(&map) {
                None => notes.push(format!("Ignored the {name}: there is no map \"{map}\".")),
                Some((w, h)) if x >= w || y >= h => notes.push(format!("Ignored the {name}: tile {x},{y} is outside the map \"{map}\".")),
                Some(_) => continue,
            }
            *slot = None;
        }
        self.blocked.retain(|&id| {
            let known = id < edge_count;
            if !known {
                notes.push(format!("Ignored the blocked step {id}: the route data has no such step."));
            }
            known
        });
        (self, notes)
    }

    /// The query string, without the `?`; empty when nothing is set.
    pub fn to_search(&self) -> String {
        let mut parts = Vec::new();
        if let Some(s) = &self.start {
            parts.push(format!("start={}", spot_text(s)));
        }
        if let Some(s) = &self.end {
            parts.push(format!("end={}", spot_text(s)));
        }
        if !self.blocked.is_empty() {
            let ids: Vec<String> = self.blocked.iter().map(u32::to_string).collect();
            parts.push(format!("blocked={}", ids.join(",")));
        }
        parts.join("&")
    }

    /// The address of the Wayfinder page with this state.
    pub fn href(&self) -> String {
        match self.to_search() {
            s if s.is_empty() => "/wayfinder/".to_string(),
            s => format!("/wayfinder/?{s}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(m: &str, x: u32, y: u32) -> Option<Spot> {
        Some((m.to_string(), x, y))
    }

    #[test]
    fn query_round_trips() {
        let q = WayQuery { start: spot("fallhaven", 3, 4), end: spot("undertell_00", 10, 0), blocked: vec![2, 9] };
        assert_eq!(q.to_search(), "start=fallhaven:3,4&end=undertell_00:10,0&blocked=2,9");
        let (back, notes) = WayQuery::from_search(&format!("?{}", q.to_search()));
        assert_eq!((back, notes), (q, vec![]));
        assert_eq!(WayQuery::default().href(), "/wayfinder/");
    }

    #[test]
    fn unknown_map_tile_out_of_range_and_stale_edge_are_ignored_with_notes() {
        let (q, notes) = WayQuery::from_search("start=nowhere:1,1&end=small:5,0&blocked=1,500");
        assert!(notes.is_empty());
        let size = |m: &str| (m == "small").then_some((5, 5));
        let (q, notes) = q.sanitize(size, 10);
        assert_eq!(q, WayQuery { start: None, end: None, blocked: vec![1] });
        assert_eq!(notes.len(), 3, "{notes:?}");
        assert!(notes[0].contains("nowhere") && notes[1].contains("5,0") && notes[2].contains("500"));
    }

    #[test]
    fn blocked_list_is_sorted_and_deduplicated() {
        let (q, _) = WayQuery::from_search("blocked=9,2,9,4,2");
        assert_eq!(q.blocked, [2, 4, 9]);
        assert_eq!(q.to_search(), "blocked=2,4,9");
    }

    #[test]
    fn malformed_parts_are_dropped_with_notes() {
        let (q, notes) = WayQuery::from_search("start=oops&end=m:1&blocked=a,3");
        assert_eq!(q, WayQuery { start: None, end: None, blocked: vec![3] });
        assert_eq!(notes.len(), 3);
    }
}
