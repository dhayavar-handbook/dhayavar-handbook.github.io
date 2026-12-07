//! Flood-fill and tile paths over a map's walkable bitmap.
//!
//! Movement rules (see `docs/superpowers/notes/wayfinder-movement-rules.md`):
//! eight neighbours, each step costs 1, a step is allowed when the target tile
//! is walkable and the pair is not in `blocked_moves`. A diagonal step may cut
//! past blocked tiles, as in the game.

use dhayavar_model::WalkBitmap;
use std::collections::{HashSet, VecDeque};

const DIRS: [(i32, i32); 8] = [(0, -1), (1, 0), (0, 1), (-1, 0), (1, -1), (1, 1), (-1, 1), (-1, -1)];

pub struct Grid<'a> {
    map: &'a WalkBitmap,
    blocked: HashSet<(u32, u32)>,
}

impl<'a> Grid<'a> {
    pub fn new(bitmap: &'a WalkBitmap) -> Grid<'a> {
        Grid { map: bitmap, blocked: bitmap.blocked_moves.iter().map(|&(a, b)| (a.min(b), a.max(b))).collect() }
    }

    fn len(&self) -> usize {
        self.map.width as usize * self.map.height as usize
    }

    fn index(&self, t: (u32, u32)) -> usize {
        t.1 as usize * self.map.width as usize + t.0 as usize
    }

    fn tile(&self, i: usize) -> (u32, u32) {
        ((i % self.map.width as usize) as u32, (i / self.map.width as usize) as u32)
    }

    /// Tiles reachable in one step from `t`.
    fn neighbours(&self, t: (u32, u32)) -> impl Iterator<Item = (u32, u32)> + '_ {
        DIRS.iter().filter_map(move |&(dx, dy)| {
            let x = u32::try_from(t.0 as i64 + dx as i64).ok()?;
            let y = u32::try_from(t.1 as i64 + dy as i64).ok()?;
            if !self.map.is_walkable(x, y) {
                return None;
            }
            let (a, b) = (self.index(t) as u32, self.index((x, y)) as u32);
            if self.blocked.contains(&(a.min(b), a.max(b))) {
                return None;
            }
            Some((x, y))
        })
    }

    /// Steps from `tile` to every tile (`None` if unreachable). All `None` when `tile` is not walkable.
    pub fn distances_from(&self, tile: (u32, u32)) -> Vec<Option<u32>> {
        let mut dist = vec![None; self.len()];
        if !self.map.is_walkable(tile.0, tile.1) {
            return dist;
        }
        let mut queue = VecDeque::new();
        dist[self.index(tile)] = Some(0);
        queue.push_back(tile);
        while let Some(t) = queue.pop_front() {
            let d = dist[self.index(t)].unwrap_or(0);
            for n in self.neighbours(t) {
                let i = self.index(n);
                if dist[i].is_none() {
                    dist[i] = Some(d + 1);
                    queue.push_back(n);
                }
            }
        }
        dist
    }

    /// A shortest tile list from `from` to `to`, both included. Every step is one
    /// move, but a diagonal one is drawn longer, so among the shortest paths it
    /// takes the one with the fewest diagonals (the least walking on screen), and
    /// among those it keeps its heading when it can.
    pub fn path(&self, from: (u32, u32), to: (u32, u32)) -> Option<Vec<(u32, u32)>> {
        let dist = self.distances_from(to);
        let mut left = dist.get(self.index_checked(from)?).copied().flatten()?;
        // Fewest diagonal steps on a shortest path from each tile to `to`, built outwards from `to`.
        let mut order: Vec<usize> = (0..dist.len()).filter(|&i| dist[i].is_some()).collect();
        order.sort_by_key(|&i| dist[i]);
        let mut diagonals = vec![0u32; dist.len()];
        for &i in &order {
            let t = self.tile(i);
            let d = dist[i].unwrap_or(0);
            if d == 0 {
                continue;
            }
            diagonals[i] = self
                .neighbours(t)
                .filter(|&n| dist[self.index(n)] == Some(d - 1))
                .map(|n| diagonals[self.index(n)] + u32::from(n.0 != t.0 && n.1 != t.1))
                .min()
                .unwrap_or(0);
        }
        let mut out = vec![from];
        let mut cur = from;
        let mut heading: Option<(i32, i32)> = None;
        while left > 0 {
            let mut best: Option<((u32, u32), (i32, i32))> = None;
            for n in self.neighbours(cur) {
                let diagonal = u32::from(n.0 != cur.0 && n.1 != cur.1);
                if dist[self.index(n)] != Some(left - 1) || diagonals[self.index(n)] + diagonal != diagonals[self.index(cur)] {
                    continue;
                }
                let dir = (n.0 as i32 - cur.0 as i32, n.1 as i32 - cur.1 as i32);
                if best.is_none() || Some(dir) == heading {
                    best = Some((n, dir));
                    if Some(dir) == heading {
                        break;
                    }
                }
            }
            let (n, dir) = best?;
            out.push(n);
            cur = n;
            heading = Some(dir);
            left -= 1;
        }
        Some(out)
    }

    fn index_checked(&self, t: (u32, u32)) -> Option<usize> {
        (t.0 < self.map.width && t.1 < self.map.height).then(|| self.index(t))
    }

    /// Region id per tile (connected walkable tiles share one); `u32::MAX` for unwalkable tiles.
    pub fn regions(&self) -> Vec<u32> {
        let mut region = vec![u32::MAX; self.len()];
        let mut next = 0;
        for i in 0..self.len() {
            let t = self.tile(i);
            if region[i] != u32::MAX || !self.map.is_walkable(t.0, t.1) {
                continue;
            }
            region[i] = next;
            let mut queue = VecDeque::from([t]);
            while let Some(c) = queue.pop_front() {
                for n in self.neighbours(c) {
                    let j = self.index(n);
                    if region[j] == u32::MAX {
                        region[j] = next;
                        queue.push_back(n);
                    }
                }
            }
            next += 1;
        }
        region
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `#` walkable, anything else blocked; rows separated by `/`.
    fn bitmap(rows: &str, blocked_moves: Vec<(u32, u32)>) -> WalkBitmap {
        let rows: Vec<&str> = rows.split('/').collect();
        let (w, h) = (rows[0].len() as u32, rows.len() as u32);
        let mut bits = vec![0u8; (w * h).div_ceil(8) as usize];
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                if c == '#' {
                    let i = y * w as usize + x;
                    bits[i / 8] |= 1 << (i % 8);
                }
            }
        }
        WalkBitmap { width: w, height: h, bits, blocked_moves }
    }

    #[test]
    fn straight_corridor_distance() {
        let b = bitmap("#####", vec![]);
        let d = Grid::new(&b).distances_from((0, 0));
        assert_eq!(d, vec![Some(0), Some(1), Some(2), Some(3), Some(4)]);
    }

    #[test]
    fn diagonal_move_costs_one_step() {
        let b = bitmap("##/##", vec![]);
        assert_eq!(Grid::new(&b).distances_from((0, 0))[3], Some(1));
    }

    #[test]
    fn corner_cutting_follows_w1_rule() {
        // W1: a diagonal step may cut past blocked tiles. Both side tiles are blocked here.
        let b = bitmap("#./.#", vec![]);
        let g = Grid::new(&b);
        assert_eq!(g.distances_from((0, 0))[3], Some(1));
        assert_eq!(g.path((0, 0), (1, 1)), Some(vec![(0, 0), (1, 1)]));
    }

    #[test]
    fn blocked_move_pair_is_not_crossed() {
        let b = bitmap("##", vec![(0, 1)]);
        let g = Grid::new(&b);
        assert_eq!(g.distances_from((0, 0)), vec![Some(0), None]);
        assert_eq!(g.distances_from((1, 0)), vec![None, Some(0)]);
        assert_eq!(g.path((0, 0), (1, 0)), None);
        // A pair given as (b, a) is read the same way.
        let b = bitmap("##", vec![(1, 0)]);
        assert_eq!(Grid::new(&b).distances_from((0, 0))[1], None);
    }

    #[test]
    fn unwalkable_start_gives_all_none() {
        let b = bitmap("#.#", vec![]);
        let g = Grid::new(&b);
        assert_eq!(g.distances_from((1, 0)), vec![None, None, None]);
        assert_eq!(g.distances_from((9, 9)), vec![None, None, None]);
        assert_eq!(g.path((1, 0), (0, 0)), None);
        assert_eq!(g.path((0, 0), (1, 0)), None);
        assert_eq!(g.path((9, 9), (0, 0)), None);
    }

    #[test]
    fn regions_split_two_rooms() {
        let b = bitmap("##.##", vec![]);
        assert_eq!(Grid::new(&b).regions(), vec![0, 0, u32::MAX, 1, 1]);
    }

    #[test]
    fn path_endpoints_and_length_match_distance() {
        let b = bitmap("####/#..#/####", vec![]);
        let g = Grid::new(&b);
        let p = g.path((0, 1), (3, 1)).unwrap();
        assert_eq!(p.first(), Some(&(0, 1)));
        assert_eq!(p.last(), Some(&(3, 1)));
        assert_eq!(p.len() as u32 - 1, g.distances_from((0, 1))[g.index((3, 1))].unwrap());
        assert_eq!(g.path((2, 0), (2, 0)), Some(vec![(2, 0)]));
    }

    #[test]
    fn path_prefers_straight_runs() {
        let b = bitmap("#####/#####/#####", vec![]);
        let p = Grid::new(&b).path((0, 0), (4, 2)).unwrap();
        let turns = p.windows(3).filter(|w| (w[1].0 as i32 - w[0].0 as i32, w[1].1 as i32 - w[0].1 as i32) != (w[2].0 as i32 - w[1].0 as i32, w[2].1 as i32 - w[1].1 as i32)).count();
        assert_eq!(p.len(), 5);
        assert!(turns <= 2, "{p:?}");
    }

    #[test]
    fn path_has_the_fewest_diagonals_of_the_shortest_paths() {
        // Eight steps whatever the order, but only four of them need to be diagonal.
        let b = bitmap("#########/#########/#########/#########/#########", vec![]);
        let p = Grid::new(&b).path((8, 0), (0, 4)).unwrap();
        let diagonals = p.windows(2).filter(|w| w[0].0 != w[1].0 && w[0].1 != w[1].1).count();
        assert_eq!(p.len(), 9);
        assert_eq!(diagonals, 4, "{p:?}");
        // From a tile one row off the goal's row, a single diagonal is enough.
        let p = Grid::new(&b).path((8, 3), (0, 4)).unwrap();
        let diagonals = p.windows(2).filter(|w| w[0].0 != w[1].0 && w[0].1 != w[1].1).count();
        assert_eq!(diagonals, 1, "{p:?}");
    }
}
