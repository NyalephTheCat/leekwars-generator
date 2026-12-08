//! Searches the fight functions need beyond the engine's A\*: cast cells (attacks spec §3.3,
//! §4.4), the closest reachable cell, paths away and toward lines (§11.3), target previews
//! (§9.7).
//!
//! Every search that the reference bills by searched cells reports them through the `searched`
//! counter it is given (one per closed A\* cell, one per dequeued BFS cell).

use leekwars_data::{Area, LaunchType};
use leekwars_engine::catalog::Attack;
use leekwars_engine::geometry::{self, AttackGeometry};
use leekwars_engine::grid::CellId;
use leekwars_engine::map::Map;

/// The geometry of an item.
pub fn geometry_of(attack: &Attack) -> AttackGeometry {
    AttackGeometry {
        launch: attack.launch,
        min_range: attack.min_range,
        max_range: attack.max_range,
        needs_los: attack.los,
        area: attack.area,
    }
}

/// Square-grid coordinates of a cell.
pub fn xy(map: &Map, cell: CellId) -> (i32, i32) {
    let g = map.grid().geometry(cell);
    (i32::from(g.x), i32::from(g.y))
}

/// The cell at `(x, y)`.
pub fn at(map: &Map, x: i32, y: i32) -> Option<CellId> {
    map.grid().at(x, y)
}

/// A\* from `start` to the nearest of `ends` (attacks spec §11.2), adding the closed cells to
/// `searched`.
pub fn astar(
    map: &Map,
    start: CellId,
    ends: &[CellId],
    ignored: &[CellId],
    searched: &mut u64,
) -> Option<Vec<CellId>> {
    let s = geometry::astar_search(map, start, ends, ignored);
    *searched += u64::from(s.searched);
    s.path
}

/// The cast mask of a launch type (attacks spec §3.3): offsets in x then y order.
pub fn cast_mask(launch: LaunchType, min: i32, max: i32) -> Vec<(i32, i32)> {
    if min > max {
        return Vec::new();
    }
    let code = i64::from(launch);
    let len = if code == 9 || code == 10 || code & 1 != 0 {
        max
    } else if code & 4 != 0 {
        max - 1
    } else {
        max / 2
    };
    let mut out = Vec::new();
    for i in 0..=2 * len {
        for j in 0..=2 * len {
            let (x, y) = (i - len, j - len);
            let d = x.abs() + y.abs();
            if d < min || d > max {
                continue;
            }
            let keep = if x == 0 && y == 0 {
                true
            } else if x == 0 || y == 0 {
                code & 1 != 0
            } else if x.abs() == y.abs() {
                code & 2 != 0
            } else {
                code & 4 != 0
            };
            if keep {
                out.push((x, y));
            }
        }
    }
    out
}

/// The cells from which an item can be cast on `target` (attacks spec §4.4): `None` for no
/// target, empty when the target is not walkable. `free(c)` = available or ignored.
pub fn possible_cast_cells(
    map: &Map,
    attack: &AttackGeometry,
    target: CellId,
    ignored: &[CellId],
) -> Vec<CellId> {
    if !map.is_walkable(target) {
        return Vec::new();
    }
    let free = |c: CellId| map.is_available(c) || ignored.contains(&c);
    let mut out = Vec::new();
    let (tx, ty) = xy(map, target);
    if i64::from(attack.launch) == 1 {
        if attack.min_range == 0 && free(target) {
            out.push(target);
        }
        let mut on = [true; 4];
        const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        for i in 1..=i32::from(attack.max_range) {
            for (d, &(dx, dy)) in DIRS.iter().enumerate() {
                if !on[d] {
                    continue;
                }
                let Some(c) = at(map, tx + dx * i, ty + dy * i) else {
                    on[d] = false;
                    continue;
                };
                if attack.needs_los && (!free(c) || !map.is_walkable(c)) {
                    on[d] = false;
                    continue;
                }
                if i >= i32::from(attack.min_range) && free(c) {
                    out.push(c);
                }
            }
        }
        return out;
    }
    for (dx, dy) in cast_mask(
        attack.launch,
        i32::from(attack.min_range),
        i32::from(attack.max_range),
    ) {
        let Some(c) = at(map, tx + dx, ty + dy) else {
            continue;
        };
        if !free(c) {
            continue;
        }
        if attack.needs_los && !geometry::line_of_sight(map, c, target, ignored) {
            continue;
        }
        out.push(c);
    }
    out
}

/// Ring scan around `target`: the smallest `r < max` with an available cell at distance `r`
/// in `from`'s component, else `max`.
fn closest_available_distance(map: &Map, from: CellId, target: CellId, max: i32) -> i32 {
    let (tx, ty) = xy(map, target);
    let ok = |c: Option<CellId>| {
        c.is_some_and(|c| map.component(c) == map.component(from) && map.is_available(c))
    };
    for r in 1..max {
        for dx in -r..=r {
            let dy = r - dx.abs();
            if ok(at(map, tx + dx, ty + dy)) || (dy != 0 && ok(at(map, tx + dx, ty - dy))) {
                return r;
            }
        }
    }
    max
}

/// Path toward the reachable cell closest to an unreachable `target` (attacks spec §11.3).
/// The map's components must be computed.
pub fn closest_reachable_path(
    map: &Map,
    from: CellId,
    target: CellId,
    searched: &mut u64,
) -> Option<Vec<CellId>> {
    let grid = map.grid();
    let mut best = grid.distance(from, target) as i32;
    let floor = closest_available_distance(map, from, target, best);
    if best <= floor {
        return None;
    }
    let mut parent: Vec<Option<CellId>> = vec![None; grid.len()];
    parent[from.index()] = Some(from);
    let mut queue = std::collections::VecDeque::from([from]);
    let mut goal = None;
    while best > floor {
        let Some(u) = queue.pop_front() else { break };
        *searched += 1;
        for c in grid.search_neighbours(u).iter().flatten().copied() {
            if parent[c.index()].is_some() || !map.is_available(c) {
                continue;
            }
            parent[c.index()] = Some(u);
            queue.push_back(c);
            let d = grid.distance(c, target) as i32;
            if d < best {
                best = d;
                goal = Some(c);
            }
        }
    }
    let goal = goal?;
    let mut path = Vec::new();
    let mut c = goal;
    while c != from {
        path.push(c);
        c = parent[c.index()]?;
    }
    path.reverse();
    Some(path)
}

/// Smallest squared distance from `c` to the cells (−1 for none).
fn distance2(map: &Map, c: CellId, cells: &[CellId]) -> i64 {
    let (x, y) = xy(map, c);
    cells
        .iter()
        .map(|&b| {
            let (bx, by) = xy(map, b);
            i64::from((x - bx) * (x - bx) + (y - by) * (y - by))
        })
        .min()
        .unwrap_or(-1)
}

/// Circle-mask ring offsets for radii `min..=max` (attacks spec §5.2 order).
fn circle_rings(min: i32, max: i32) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    if min == 0 {
        out.push((0, 0));
    }
    for s in min.max(1)..=max {
        out.extend((0..s).map(|i| (s - i, -i)));
        out.extend((0..s).map(|i| (-i, -(s - i))));
        out.extend((0..s).map(|i| (-(s - i), i)));
        out.extend((0..s).map(|i| (i, s - i)));
    }
    out
}

/// Path away from `bad` cells within `max_distance` steps (attacks spec §11.3).
pub fn path_away(
    map: &Map,
    start: CellId,
    bad: &[CellId],
    max_distance: i32,
    searched: &mut u64,
) -> Option<Vec<CellId>> {
    if max_distance < 1 {
        return None;
    }
    let current = distance2(map, start, bad);
    let (x, y) = xy(map, start);
    let mut candidates: Vec<(CellId, i64)> = Vec::new();
    for (dx, dy) in circle_rings(1, max_distance) {
        let Some(c) = at(map, x + dx, y + dy) else {
            continue;
        };
        if !map.is_available(c) {
            continue;
        }
        let d = distance2(map, c, bad);
        if d > current {
            candidates.push((c, d));
        }
    }
    // Stable sort, farthest first.
    candidates.sort_by_key(|c| std::cmp::Reverse(c.1));
    for (c, _) in candidates {
        if let Some(path) = astar(map, start, &[c], &[], searched)
            && path.len() as i32 <= max_distance
        {
            return Some(path);
        }
    }
    None
}

/// The cells of the line through `c1` and `c2`, extended both ways to the map's edge
/// (obstacles included): `c1` and onward first, then backward. `None` when `c1 = c2`.
pub fn line_cells(map: &Map, c1: CellId, c2: CellId) -> Option<Vec<CellId>> {
    let (x1, y1) = xy(map, c1);
    let (x2, y2) = xy(map, c2);
    let (dx, dy) = ((x2 - x1).signum(), (y2 - y1).signum());
    if dx == 0 && dy == 0 {
        return None;
    }
    let mut cells = Vec::new();
    let mut k = 0;
    while let Some(c) = at(map, x1 + k * dx, y1 + k * dy) {
        cells.push(c);
        k += 1;
    }
    let mut k = 1;
    while let Some(c) = at(map, x1 - k * dx, y1 - k * dy) {
        cells.push(c);
        k += 1;
    }
    Some(cells)
}

/// The targets an item would hit if cast from `from` on `target` (attacks spec §9.7): entities
/// in the area, effect by effect, filtered by each effect's target mask; the caster appended
/// after an ON_CASTER effect.
pub fn target_preview(
    fight: &leekwars_engine::fight::Fight<'_>,
    attack: &Attack,
    caster: leekwars_engine::map::EntityId,
    from: CellId,
    target: CellId,
) -> Vec<leekwars_engine::map::EntityId> {
    let map = &fight.map;
    let roster = |e: leekwars_engine::map::EntityId| fight.entity(e).team;
    let cells = geometry::area_cells(
        map,
        &geometry_of(attack),
        from,
        target,
        Some(caster),
        &roster,
    );
    let entities: Vec<_> = cells.iter().filter_map(|&c| map.occupant(c)).collect();
    let mut out: Vec<leekwars_engine::map::EntityId> = Vec::new();
    for params in &attack.effects {
        for &e in &entities {
            if !fight.entity(e).is_alive() || !fight.accepts(params.targets, caster, e) {
                continue;
            }
            if !out.contains(&e) {
                out.push(e);
            }
        }
        if params
            .modifiers
            .contains(leekwars_data::EffectModifiers::ON_CASTER)
            && !out.contains(&caster)
        {
            out.push(caster);
        }
    }
    out
}

/// Whether an area code needs a caster (entity areas are empty without one).
pub fn area_needs_caster(area: Area) -> bool {
    matches!(area, Area::Enemies | Area::Allies)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks() {
        assert_eq!(circle_rings(1, 1), [(1, 0), (0, -1), (-1, 0), (0, 1)]);
        // Line, range 1..2: the four arms.
        let m = cast_mask(LaunchType::Line, 1, 2);
        assert_eq!(m.len(), 8);
        assert_eq!(m[0], (-2, 0));
        // Star, 0..1 keeps the centre.
        assert!(cast_mask(LaunchType::Star, 0, 1).contains(&(0, 0)));
    }
}
