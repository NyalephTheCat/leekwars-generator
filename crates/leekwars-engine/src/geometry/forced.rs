//! Forced-movement destinations (§10.1-10.3).
//!
//! Each function returns where an entity standing on `entity` ends up; the entity's own cell
//! when it does not move. Destinations are computed from the entity's current cell; states
//! that prevent sliding (ROOTED, STATIC) are the caller's business (§10.4).

use super::direction;
use crate::grid::CellId;
use crate::map::Map;

/// Attract destination (§10.1): if the entity is on the far side of `target` as seen from
/// the caster (the signs of `entity − caster` are the opposite of those of
/// `target − entity`), it slides toward `target`, stopping before the first unavailable cell.
pub fn attract_destination(map: &Map, entity: CellId, target: CellId, caster: CellId) -> CellId {
    let grid = map.grid();
    let (cdx, cdy) = direction(grid, caster, entity);
    let (dx, dy) = direction(grid, entity, target);
    if cdx != -dx || cdy != -dy {
        return entity;
    }
    slide_toward(map, entity, target, (dx, dy))
}

/// Push destination (§10.2): if the entity lies between the caster and `target` (the signs
/// of `entity − caster` equal those of `target − entity`), it slides toward `target`, stopping
/// before the first unavailable cell.
pub fn push_destination(map: &Map, entity: CellId, target: CellId, caster: CellId) -> CellId {
    let grid = map.grid();
    let (cdx, cdy) = direction(grid, caster, entity);
    let (dx, dy) = direction(grid, entity, target);
    if cdx != dx || cdy != dy {
        return entity;
    }
    slide_toward(map, entity, target, (dx, dy))
}

/// Repel destination (§10.3): the entity slides directly away from the caster (diagonally
/// if it is not aligned with it) by up to `distance` cells, stopping at the map edge or
/// before the first unavailable cell. An entity on the caster's cell does not move.
pub fn repel_destination(map: &Map, entity: CellId, caster: CellId, distance: i32) -> CellId {
    let grid = map.grid();
    let (dx, dy) = direction(grid, caster, entity);
    if (dx, dy) == (0, 0) {
        return entity;
    }
    let mut current = entity;
    for _ in 0..distance {
        match grid.offset(current, dx, dy) {
            Some(next) if map.is_available(next) => current = next,
            _ => break,
        }
    }
    current
}

/// Steps from `from` by `(dx, dy)` until `target`, stopping before an unavailable cell.
///
/// Spec §10.2 (open point): a diagonal walk that misses the target would leave the map, which
/// crashes the reference; here leaving the map simply stops the walk.
fn slide_toward(map: &Map, from: CellId, target: CellId, (dx, dy): (i32, i32)) -> CellId {
    let grid = map.grid();
    let mut current = from;
    while current != target {
        match grid.offset(current, dx, dy) {
            Some(next) if map.is_available(next) => current = next,
            _ => break,
        }
    }
    current
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::test_util::*;
    use crate::map::EntityId;

    const X: i32 = CENTRE.0;
    const Y: i32 = CENTRE.1;

    #[test]
    fn attract() {
        // Caster at x, target next to it, entity 5 cells east: pulled to the target.
        let mut map = Map::new();
        let caster = c(X, Y);
        let target = c(X + 1, Y);
        let entity = c(X + 5, Y);
        map.place(EntityId(0), caster);
        map.place(EntityId(1), entity);
        assert_eq!(attract_destination(&map, entity, target, caster), target);
        // Stops before an obstacle or another entity.
        block(&mut map, X + 2, Y);
        assert_eq!(
            attract_destination(&map, entity, target, caster),
            c(X + 3, Y)
        );
        map.place(EntityId(2), c(X + 4, Y));
        assert_eq!(attract_destination(&map, entity, target, caster), entity);
        // Entity between caster and target, or on the target: no move.
        let map = Map::new();
        let far_target = c(X + 6, Y);
        assert_eq!(
            attract_destination(&map, entity, far_target, caster),
            entity
        );
        assert_eq!(attract_destination(&map, target, target, caster), target);
        // Vertical, northward from the south.
        assert_eq!(
            attract_destination(&map, c(X, Y + 4), c(X, Y + 1), caster),
            c(X, Y + 1)
        );
        // Diagonal: entity at (+3,+3), target (+1,+1).
        assert_eq!(
            attract_destination(&map, c(X + 3, Y + 3), c(X + 1, Y + 1), caster),
            c(X + 1, Y + 1)
        );
    }

    #[test]
    fn push() {
        let mut map = Map::new();
        let caster = c(X, Y);
        let entity = c(X + 1, Y);
        let target = c(X + 4, Y);
        map.place(EntityId(0), caster);
        map.place(EntityId(1), entity);
        assert_eq!(push_destination(&map, entity, target, caster), target);
        map.place(EntityId(2), c(X + 3, Y));
        assert_eq!(push_destination(&map, entity, target, caster), c(X + 2, Y));
        block(&mut map, X + 2, Y);
        assert_eq!(push_destination(&map, entity, target, caster), entity);
        // Entity not between caster and target: stays.
        let map = Map::new();
        assert_eq!(push_destination(&map, entity, c(X - 3, Y), caster), entity);
        assert_eq!(
            push_destination(&map, c(X, Y + 1), target, caster),
            c(X, Y + 1)
        );
        // Pushing toward the map edge stops at the edge cell.
        assert_eq!(
            push_destination(&map, c(33, 0), c(34, 0), c(32, 0)),
            c(34, 0)
        );
    }

    #[test]
    fn repel() {
        let mut map = Map::new();
        let caster = c(X, Y);
        map.place(EntityId(0), caster);
        let entity = c(X, Y - 1);
        map.place(EntityId(1), entity);
        assert_eq!(repel_destination(&map, entity, caster, 3), c(X, Y - 4));
        assert_eq!(repel_destination(&map, entity, caster, 0), entity);
        assert_eq!(repel_destination(&map, entity, caster, -2), entity);
        block(&mut map, X, Y - 3);
        assert_eq!(repel_destination(&map, entity, caster, 3), c(X, Y - 2));
        // Diagonal when not aligned: (+1,+2) moves along (+1,+1).
        assert_eq!(
            repel_destination(&map, c(X + 1, Y + 2), caster, 2),
            c(X + 3, Y + 4)
        );
        // Caster's own cell: no move.
        assert_eq!(repel_destination(&map, caster, caster, 3), caster);
        // Map edge: (33,0) repelled east from (30,0) by 5 stops at (34,0).
        assert_eq!(
            repel_destination(&Map::new(), c(33, 0), c(30, 0), 5),
            c(34, 0)
        );
    }
}
