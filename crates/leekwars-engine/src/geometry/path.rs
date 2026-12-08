//! Path searches (§11.2, §11.3).

use std::collections::VecDeque;

use crate::grid::{CELL_COUNT, CellId};
use crate::map::Map;

/// Neighbour offsets in search order: south, west, north, east (§1.5).
const SEARCH_ORDER: [(i32, i32); 4] = [(0, 1), (-1, 0), (0, -1), (1, 0)];

/// Outcome of an A\* search.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PathSearch {
    /// The path (see [`astar_path`]).
    pub path: Option<Vec<CellId>>,
    /// Cells closed during the search, the amount LeekScript bills path searches by (§11.2).
    pub searched: u32,
}

/// Shortest path from `start` to the nearest cell of `ends` (`getAStarPath`, §11.2).
///
/// Returns the cells after `start`, up to and including the end cell reached — except that
/// an end cell holding an entity (and not in `ignored`) is dropped, so the path stops next to
/// it; the result can then be empty, which is not `None`. `None` when no end is reachable,
/// `ends` is empty or `start` is one of `ends`.
///
/// Walks through walkable cells; cells holding an entity are passable only when in `ignored`
/// or `ends`. Ties between equally short paths follow the reference's binary heap exactly.
pub fn astar_path(
    map: &Map,
    start: CellId,
    ends: &[CellId],
    ignored: &[CellId],
) -> Option<Vec<CellId>> {
    astar_search(map, start, ends, ignored).path
}

/// Per-thread A\* state, reused across searches: generation stamps replace clearing.
struct Scratch {
    generation: u32,
    visited: [u32; CELL_COUNT],
    closed: [u32; CELL_COUNT],
    cost: [u32; CELL_COUNT],
    parent: [u16; CELL_COUNT],
    heap: Heap,
}

thread_local! {
    static SCRATCH: std::cell::RefCell<Box<Scratch>> = std::cell::RefCell::new(Box::new(Scratch {
        generation: 0,
        visited: [0; CELL_COUNT],
        closed: [0; CELL_COUNT],
        cost: [0; CELL_COUNT],
        parent: [0; CELL_COUNT],
        heap: Heap::default(),
    }));
}

/// [`astar_path`], also reporting how many cells the search closed.
pub fn astar_search(map: &Map, start: CellId, ends: &[CellId], ignored: &[CellId]) -> PathSearch {
    if ends.is_empty() || ends.contains(&start) {
        return PathSearch {
            path: None,
            searched: 0,
        };
    }
    SCRATCH.with(|scratch| match scratch.try_borrow_mut() {
        Ok(mut scratch) => search(&mut scratch, map, start, ends, ignored),
        // Re-entrant call (not expected): use a fresh state.
        Err(_) => search(
            &mut Box::new(Scratch {
                generation: 0,
                visited: [0; CELL_COUNT],
                closed: [0; CELL_COUNT],
                cost: [0; CELL_COUNT],
                parent: [0; CELL_COUNT],
                heap: Heap::default(),
            }),
            map,
            start,
            ends,
            ignored,
        ),
    })
}

fn search(
    s: &mut Scratch,
    map: &Map,
    start: CellId,
    ends: &[CellId],
    ignored: &[CellId],
) -> PathSearch {
    let grid = map.grid();
    s.generation = s.generation.wrapping_add(1);
    if s.generation == 0 {
        s.visited = [0; CELL_COUNT];
        s.closed = [0; CELL_COUNT];
        s.generation = 1;
    }
    let generation = s.generation;
    let end_coordinates: smallvec::SmallVec<[(i16, i16); 4]> = ends
        .iter()
        .map(|&e| {
            let g = grid.geometry(e);
            (g.x, g.y)
        })
        .collect();
    let heuristic = |cell: CellId| -> u32 {
        let g = grid.geometry(cell);
        end_coordinates
            .iter()
            .map(|&(x, y)| (g.x - x).unsigned_abs() as u32 + (g.y - y).unsigned_abs() as u32)
            .min()
            .unwrap_or(0)
    };
    let mut searched = 0;
    s.heap.slots.clear();
    s.visited[start.index()] = generation;
    s.cost[start.index()] = 0;
    s.heap.push(start, 0);

    while let Some(u) = s.heap.pop() {
        if s.closed[u.index()] == generation {
            continue;
        }
        s.closed[u.index()] = generation;
        searched += 1;

        if ends.contains(&u) {
            let length = s.cost[u.index()];
            let mut path = Vec::with_capacity(length as usize);
            let mut cell = u;
            for _ in 0..length {
                path.push(cell);
                cell = CellId(s.parent[cell.index()]);
            }
            path.reverse();
            if let Some(&last) = path.last()
                && map.occupant(last).is_some()
                && !ignored.contains(&last)
            {
                path.pop();
            }
            return PathSearch {
                path: Some(path),
                searched,
            };
        }

        let next_cost = s.cost[u.index()] + 1;
        for c in grid.search_neighbours(u).iter().flatten().copied() {
            if s.closed[c.index()] == generation || !map.is_walkable(c) {
                continue;
            }
            if map.occupant(c).is_some() && !ignored.contains(&c) && !ends.contains(&c) {
                continue;
            }
            if s.visited[c.index()] != generation || next_cost < s.cost[c.index()] {
                s.cost[c.index()] = next_cost;
                s.parent[c.index()] = u.0;
                s.visited[c.index()] = generation;
                s.heap.push(c, next_cost + heuristic(c));
            }
        }
    }
    PathSearch {
        path: None,
        searched,
    }
}

/// The cells of `wanted` reachable from `start`, in `wanted`'s order (§11.3, "reachable
/// cells").
///
/// Breadth-first search from `start` through walkable cells that are empty or in `ignored`;
/// no distance limit. `start` itself counts as reached.
///
/// Signature note: the spec defines this search with a list of wanted cells and no movement
/// point limit, so it takes `wanted` rather than an MP budget.
///
/// Spec §11.3: the reference stops as soon as every wanted cell is reached; that only saves
/// work and does not change the result. Whether `start` counts as reached is not stated; we
/// count it (the search starts there).
pub fn reachable_cells(
    map: &Map,
    start: CellId,
    wanted: &[CellId],
    ignored: &[CellId],
) -> Vec<CellId> {
    let grid = map.grid();
    let mut reached = [false; CELL_COUNT];
    let mut missing = wanted.iter().filter(|&&c| c != start).count();
    reached[start.index()] = true;
    let mut queue = VecDeque::from([start]);
    while missing > 0
        && let Some(u) = queue.pop_front()
    {
        for (dx, dy) in SEARCH_ORDER {
            let Some(c) = grid.offset(u, dx, dy) else {
                continue;
            };
            if reached[c.index()]
                || !map.is_walkable(c)
                || (map.occupant(c).is_some() && !ignored.contains(&c))
            {
                continue;
            }
            reached[c.index()] = true;
            missing -= wanted.iter().filter(|&&w| w == c).count();
            queue.push_back(c);
        }
    }
    wanted
        .iter()
        .copied()
        .filter(|c| reached[c.index()])
        .collect()
}

/// Binary min-heap on integer weights, reproducing `java.util.PriorityQueue`'s sift order so
/// that ties resolve exactly as in the reference (§11.2).
#[derive(Default)]
struct Heap {
    slots: Vec<(CellId, u32)>,
}

impl Heap {
    fn push(&mut self, cell: CellId, weight: u32) {
        let mut k = self.slots.len();
        self.slots.push((cell, weight));
        while k > 0 {
            let p = (k - 1) / 2;
            if weight >= self.slots[p].1 {
                break;
            }
            self.slots[k] = self.slots[p];
            k = p;
        }
        self.slots[k] = (cell, weight);
    }

    fn pop(&mut self) -> Option<CellId> {
        let last = self.slots.pop()?;
        let size = self.slots.len();
        if size == 0 {
            return Some(last.0);
        }
        let result = self.slots[0].0;
        let mut k = 0;
        let half = size / 2;
        while k < half {
            let mut child = 2 * k + 1;
            if child + 1 < size && self.slots[child].1 > self.slots[child + 1].1 {
                child += 1;
            }
            if last.1 <= self.slots[child].1 {
                break;
            }
            self.slots[k] = self.slots[child];
            k = child;
        }
        self.slots[k] = last;
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::test_util::*;
    use crate::map::EntityId;

    const X: i32 = CENTRE.0;
    const Y: i32 = CENTRE.1;

    fn assert_walkable_path(map: &Map, start: CellId, path: &[CellId]) {
        let grid = map.grid();
        let mut previous = start;
        for &cell in path {
            assert_eq!(grid.distance(previous, cell), 1);
            assert!(map.is_walkable(cell));
            previous = cell;
        }
    }

    #[test]
    fn heap_matches_java_priority_queue() {
        // Equal weights do not come out in insertion order: ties resolve by heap position.
        let mut heap = Heap::default();
        for (i, w) in [4, 4, 4, 2, 4, 4, 2].into_iter().enumerate() {
            heap.push(CellId(i as u16), w);
        }
        let order: Vec<u16> = std::iter::from_fn(|| heap.pop()).map(|c| c.0).collect();
        // Hand-run of the sift-up/sift-down rules of §11.2.
        assert_eq!(order, [3, 6, 5, 4, 1, 2, 0]);
    }

    #[test]
    fn straight_path() {
        let map = Map::new();
        let search = astar_search(&map, c(X, Y), &[c(X + 2, Y)], &[]);
        assert_eq!(search.path, Some(vec![c(X + 1, Y), c(X + 2, Y)]));
        assert_eq!(search.searched, 3);
    }

    #[test]
    fn ties_follow_the_heap() {
        // Two shortest paths to (+1,+1); the heap order makes the south one win.
        let map = Map::new();
        let search = astar_search(&map, c(X, Y), &[c(X + 1, Y + 1)], &[]);
        assert_eq!(search.path, Some(vec![c(X, Y + 1), c(X + 1, Y + 1)]));
        assert_eq!(search.searched, 4);
    }

    #[test]
    fn around_a_wall() {
        // Wall at x+1 from y−2 to y+2: the path must go around (length 2 + 2·3 = 8 → 2 + 6).
        let mut map = Map::new();
        for dy in -2..=2 {
            block(&mut map, X + 1, Y + dy);
        }
        let start = c(X, Y);
        let end = c(X + 2, Y);
        let path = astar_path(&map, start, &[end], &[]).expect("a path");
        assert_eq!(path.len(), 8);
        assert_eq!(path.last(), Some(&end));
        assert_walkable_path(&map, start, &path);
        // Deterministic.
        assert_eq!(astar_path(&map, start, &[end], &[]), Some(path));
    }

    #[test]
    fn entities_block_unless_ignored_or_ends() {
        let mut map = Map::new();
        let start = c(X, Y);
        map.place(EntityId(0), start);
        // A corridor: walls north and south of the row y, entity in the middle.
        for dx in 0..=4 {
            block(&mut map, X + dx, Y - 1);
            block(&mut map, X + dx, Y + 1);
        }
        block(&mut map, X - 1, Y);
        map.place(EntityId(1), c(X + 2, Y));
        let end = c(X + 4, Y);
        assert_eq!(astar_path(&map, start, &[end], &[]), None);
        let through = astar_path(&map, start, &[end], &[c(X + 2, Y)]).expect("a path");
        assert_eq!(through, (1..=4).map(|i| c(X + i, Y)).collect::<Vec<_>>());
        // An occupied end is reached but dropped from the path.
        assert_eq!(
            astar_path(&map, start, &[c(X + 2, Y)], &[]),
            Some(vec![c(X + 1, Y)])
        );
        // … unless ignored.
        assert_eq!(
            astar_path(&map, start, &[c(X + 2, Y)], &[c(X + 2, Y)]),
            Some(vec![c(X + 1, Y), c(X + 2, Y)])
        );
        // Adjacent occupied end: empty path, not none.
        let mut map = Map::new();
        map.place(EntityId(1), c(X + 1, Y));
        assert_eq!(astar_path(&map, start, &[c(X + 1, Y)], &[]), Some(vec![]));
    }

    #[test]
    fn degenerate_inputs() {
        let map = Map::new();
        let start = c(X, Y);
        assert_eq!(astar_search(&map, start, &[], &[]).path, None);
        assert_eq!(astar_path(&map, start, &[c(X + 3, Y), start], &[]), None);
        // Unreachable: the end is walled in.
        let mut map = Map::new();
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            block(&mut map, X + 5 + dx, Y + dy);
        }
        let search = astar_search(&map, start, &[c(X + 5, Y)], &[]);
        assert_eq!(search.path, None);
        // Every walkable cell of the start's component was closed.
        assert_eq!(search.searched as usize, map.grid().len() - 5);
    }

    #[test]
    fn several_ends_take_the_nearest() {
        let map = Map::new();
        let start = c(X, Y);
        let path = astar_path(&map, start, &[c(X + 6, Y), c(X, Y - 2)], &[]).expect("a path");
        assert_eq!(path, [c(X, Y - 1), c(X, Y - 2)]);
    }

    #[test]
    fn reachable() {
        let mut map = Map::new();
        let start = c(X, Y);
        map.place(EntityId(0), start);
        // Wall in (+5,0).
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            block(&mut map, X + 5 + dx, Y + dy);
        }
        let walled = c(X + 5, Y);
        let free = c(X - 3, Y + 2);
        let obstacle = c(X + 4, Y);
        map.place(EntityId(1), c(X, Y - 3));
        let occupied = c(X, Y - 3);
        assert_eq!(
            reachable_cells(&map, start, &[walled, free, obstacle, occupied, start], &[]),
            [free, start]
        );
        assert_eq!(
            reachable_cells(&map, start, &[occupied, free], &[occupied]),
            [occupied, free]
        );
        assert!(reachable_cells(&map, start, &[], &[]).is_empty());
    }
}
