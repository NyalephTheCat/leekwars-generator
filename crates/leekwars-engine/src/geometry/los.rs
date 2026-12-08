//! Line of sight (§4).

use leekwars_data::Area;

use super::{AttackGeometry, first_entity, xy};
use crate::grid::CellId;
use crate::map::Map;

/// Line of sight from `from` to `to` (the core algorithm of §4.2, with "no attack": a line of
/// sight is always required).
///
/// The cells of the segment are visited column by column (x offsets), each column covering
/// the rows the ideal line crosses. The walk fails on a cell outside the map or an obstacle —
/// including `from` and `to` themselves. An entity is fine on `from`, ends the walk
/// successfully on `to`, is passed over on a cell of `ignored`, and blocks anywhere else.
/// This is LeekScript's `lineOfSight(start, end, ignore)`.
pub fn line_of_sight(map: &Map, from: CellId, to: CellId, ignored: &[CellId]) -> bool {
    let grid = map.grid();
    let (fx, fy) = xy(grid, from);
    let (tx, ty) = xy(grid, to);
    let a = (fy - ty).abs();
    let b = (fx - tx).abs();
    let sx = if fx > tx { -1 } else { 1 };
    let sy = if fy < ty { 1 } else { -1 };

    // Visits one cell; `Some(result)` ends the walk.
    let visit = |x: i32, y: i32| -> Option<bool> {
        let Some(cell) = grid.at(x, y) else {
            return Some(false);
        };
        if !map.is_walkable(cell) {
            return Some(false);
        }
        if map.occupant(cell).is_some() {
            if cell == from {
                return None;
            }
            if cell == to {
                return Some(true);
            }
            if ignored.contains(&cell) {
                return None;
            }
            return Some(false);
        }
        None
    };
    // Visits the rows `h..h + n` of column `p`.
    let column = |p: i32, h: i32, n: i32| -> Option<bool> {
        (0..n).find_map(|k| visit(fx + p * sx, fy + (h + k) * sy))
    };

    if b == 0 {
        return column(0, 0, a + 1).unwrap_or(true);
    }
    // Spec §4.2 step 3: evaluated in this order, in doubles.
    let d = f64::from(a) / f64::from(b) / 2.0;
    let mut h = 0;
    for i in 0..b {
        let yv = 0.5 + f64::from(2 * i + 1) * d;
        let n = (yv - 0.00001).ceil() as i32 - h;
        if let Some(result) = column(i, h, n) {
            return result;
        }
        h = (yv + 0.00001).floor() as i32;
    }
    column(b, h, a + 1 - h).unwrap_or(true)
}

/// Line of sight required to use an attack (§4.1 with §4.2 step 1).
///
/// Always true for an attack that does not need a line of sight (no other check). Otherwise
/// [`line_of_sight`] with the caster's cell `from` ignored and, for a first-in-line area, the
/// first entity found from `from` toward `to` within the attack's range (§5.5) ignored too.
pub fn attack_line_of_sight(map: &Map, attack: &AttackGeometry, from: CellId, to: CellId) -> bool {
    if !attack.needs_los {
        return true;
    }
    let mut ignored = [from, from];
    let mut count = 1;
    if attack.area == Area::FirstInline
        && let Some(first) = first_entity(map, from, to, attack.min_range, attack.max_range)
    {
        ignored[1] = first;
        count = 2;
    }
    line_of_sight(map, from, to, &ignored[..count])
}

#[cfg(test)]
mod tests {
    use leekwars_data::LaunchType;

    use super::*;
    use crate::geometry::test_util::*;
    use crate::map::EntityId;

    const X: i32 = CENTRE.0;
    const Y: i32 = CENTRE.1;

    #[test]
    fn straight_lines() {
        let mut map = Map::new();
        let (from, to) = (c(X, Y), c(X + 4, Y));
        assert!(line_of_sight(&map, from, to, &[]));
        assert!(line_of_sight(&map, from, from, &[]));
        // Cells off the segment do not matter.
        block(&mut map, X + 2, Y + 1);
        block(&mut map, X + 5, Y);
        assert!(line_of_sight(&map, from, to, &[]));
        block(&mut map, X + 2, Y);
        assert!(!line_of_sight(&map, from, to, &[]));
        assert!(!line_of_sight(&map, to, from, &[]));
        // Vertical.
        let mut map = Map::new();
        block(&mut map, X, Y - 3);
        assert!(!line_of_sight(&map, c(X, Y), c(X, Y - 5), &[]));
        assert!(line_of_sight(&map, c(X, Y), c(X, Y + 5), &[]));
    }

    #[test]
    fn obstacle_on_either_end_blocks() {
        let mut map = Map::new();
        block(&mut map, X + 3, Y);
        assert!(!line_of_sight(&map, c(X, Y), c(X + 3, Y), &[]));
        assert!(!line_of_sight(&map, c(X + 3, Y), c(X, Y), &[]));
        assert!(!line_of_sight(&map, c(X + 3, Y), c(X + 3, Y), &[]));
    }

    #[test]
    fn entities() {
        let mut map = Map::new();
        let (from, to) = (c(X, Y), c(X + 4, Y));
        map.place(EntityId(0), from);
        map.place(EntityId(1), to);
        assert!(line_of_sight(&map, from, to, &[]));
        map.place(EntityId(2), c(X + 2, Y));
        assert!(!line_of_sight(&map, from, to, &[]));
        assert!(line_of_sight(&map, from, to, &[c(X + 2, Y)]));
        // Ignoring an obstacle cell does nothing: obstacles always block.
        let mut map = Map::new();
        block(&mut map, X + 2, Y);
        assert!(!line_of_sight(&map, from, to, &[c(X + 2, Y)]));
    }

    #[test]
    fn entity_on_end_is_fine() {
        // (0,0) → (1,2): columns visit (0,0) (0,1) then (1,1) (1,2). An entity on the end
        // cell is fine; an obstacle before it still blocks.
        let mut map = Map::new();
        let (from, to) = (c(X, Y), c(X + 1, Y + 2));
        map.place(EntityId(1), to);
        assert!(line_of_sight(&map, from, to, &[]));
        block(&mut map, X + 1, Y + 1);
        assert!(!line_of_sight(&map, from, to, &[]));
    }

    #[test]
    fn visited_cells_of_a_slanted_line() {
        // (0,0) → (2,1): visits (0,0) | (1,0) (1,1) | (2,1).
        let (from, to) = (c(X, Y), c(X + 2, Y + 1));
        for (ox, oy, visited) in [(1, 0, true), (1, 1, true), (0, 1, false), (2, 0, false)] {
            let mut map = Map::new();
            block(&mut map, X + ox, Y + oy);
            assert_eq!(!line_of_sight(&map, from, to, &[]), visited, "({ox},{oy})");
            // Symmetric case mirrored on both axes.
            let mut map = Map::new();
            block(&mut map, X - ox, Y - oy);
            assert_eq!(
                !line_of_sight(&map, c(X, Y), c(X - 2, Y - 1), &[]),
                visited,
                "mirrored ({ox},{oy})"
            );
        }
    }

    #[test]
    fn diagonals_pass_between_corners() {
        let mut map = Map::new();
        block(&mut map, X + 1, Y);
        block(&mut map, X, Y + 1);
        assert!(line_of_sight(&map, c(X, Y), c(X + 2, Y + 2), &[]));
        block(&mut map, X + 1, Y + 1);
        assert!(!line_of_sight(&map, c(X, Y), c(X + 2, Y + 2), &[]));
    }

    #[test]
    fn along_the_map_edge() {
        let map = Map::new();
        // (0,0) → (2,−1) visits (0,0) | (1,0) (1,−1) | (2,−1): all inside the diamond.
        assert!(line_of_sight(&map, c(0, 0), c(2, -1), &[]));
        // (1,−1) → (2,1) visits (1,−1) (1,0) | (2,0) (2,1).
        assert!(line_of_sight(&map, c(1, -1), c(2, 1), &[]));
        // The corner-to-corner diagonal along the north-west edge.
        assert!(line_of_sight(&map, c(0, 0), c(17, -17), &[]));
    }

    #[test]
    fn attack_entry_point() {
        let mut map = Map::new();
        let from = c(X, Y);
        let to = c(X + 4, Y);
        map.place(EntityId(0), from);
        map.place(EntityId(1), c(X + 2, Y));
        let mut attack = AttackGeometry {
            launch: LaunchType::Line,
            min_range: 1,
            max_range: 6,
            needs_los: true,
            area: Area::Point,
        };
        assert!(!attack_line_of_sight(&map, &attack, from, to));
        // First in line: the first entity on the way is ignored.
        attack.area = Area::FirstInline;
        assert!(attack_line_of_sight(&map, &attack, from, to));
        // … but only the first one.
        map.place(EntityId(2), c(X + 3, Y));
        assert!(!attack_line_of_sight(&map, &attack, from, to));
        // No LoS needed: true even through obstacles.
        block(&mut map, X + 1, Y);
        attack.needs_los = false;
        assert!(attack_line_of_sight(&map, &attack, from, to));
    }
}
