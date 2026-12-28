//! Areas of effect (§5).

use std::cmp::Ordering;

use leekwars_data::Area;

use super::{AttackGeometry, direction, xy};
use crate::grid::{CellId, Grid};
use crate::map::{EntityId, Map};

/// What areas need to know about the entities standing on the map.
///
/// The ENEMIES and ALLIES areas (§5.6) select entities by team. Entities on the map are
/// exactly the alive entities with a cell, and [`EntityId`] is their fight id, so the map's
/// occupancy plus this lookup is enough. Any `Fn(EntityId) -> usize` closure returning the
/// team index is a `Roster`.
pub trait Roster {
    /// Team index of an entity standing on the map.
    fn team(&self, entity: EntityId) -> usize;

    /// Whether the ALLIES area cast by `caster` skips `entity` although they are on the same
    /// team (§5.6 step 3: a caster named exactly `"graal"` skips entities whose name contains
    /// `"crystal"`). Never, by default.
    fn excluded_from_allies(&self, caster: EntityId, entity: EntityId) -> bool {
        let _ = (caster, entity);
        false
    }
}

impl<F: Fn(EntityId) -> usize> Roster for F {
    fn team(&self, entity: EntityId) -> usize {
        self(entity)
    }
}

/// Cells of an attack's area, in the exact order of §5 (which fixes the order targets are
/// processed in).
///
/// - `launch`: the caster's cell at the time of the use (laser direction, first in line,
///   perpendicular line);
/// - `target`: the targeted cell;
/// - `caster`: the casting entity, `None` for a LeekScript preview from a cast cell (the
///   ENEMIES and ALLIES areas are then empty);
/// - `roster`: teams of the entities on the map (ENEMIES and ALLIES only).
///
/// Unknown area codes ([`Area::Other`]) give an empty area.
pub fn area_cells<R: Roster + ?Sized>(
    map: &Map,
    attack: &AttackGeometry,
    launch: CellId,
    target: CellId,
    caster: Option<EntityId>,
    roster: &R,
) -> AreaCells {
    match attack.area {
        Area::Point => smallvec::smallvec![target],
        Area::LaserLine => laser_line(map, attack, launch, target),
        Area::FirstInline => first_entity(map, launch, target, attack.min_range, attack.max_range)
            .into_iter()
            .collect(),
        Area::Enemies | Area::Allies => {
            let Some(caster) = caster else {
                return AreaCells::new();
            };
            let team = roster.team(caster);
            let allies = attack.area == Area::Allies;
            entities_by_fid(map)
                .into_iter()
                .filter(|&(entity, _)| {
                    if allies {
                        roster.team(entity) == team && !roster.excluded_from_allies(caster, entity)
                    } else {
                        roster.team(entity) != team
                    }
                })
                .map(|(_, cell)| cell)
                .collect()
        }
        area => {
            let grid = map.grid();
            let offsets = match area {
                Area::PerpendicularLine => perpendicular_line(grid, launch, target),
                _ => cached_mask(area),
            };
            offsets
                .iter()
                .filter_map(|&(ox, oy)| grid.offset(target, ox, oy))
                .filter(|&cell| map.is_walkable(cell))
                .collect()
        }
    }
}

/// Attenuation of an area effect on `cell` when `target` was aimed at (§5.7): `1.0` for laser,
/// first-in-line, enemies and allies areas; otherwise `1.0 − d·0.2` with `d` the Manhattan
/// distance between the two cells, computed in that order in doubles (so `0.3999999999999999`
/// at distance 3).
pub fn area_factor(area: Area, target: CellId, cell: CellId, grid: &Grid) -> f64 {
    match area {
        Area::LaserLine | Area::FirstInline | Area::Allies | Area::Enemies => 1.0,
        _ => 1.0 - f64::from(grid.distance(target, cell)) * 0.2,
    }
}

/// The first cell holding an entity on the way from `from` toward `target` (`firstEntity`,
/// §5.5).
///
/// Steps by the per-axis signs of `target − from` (diagonally when both are non-zero, even if
/// the target is not on that diagonal), starting one step from `from` at range 1. Stops at the
/// map edge, at an obstacle or past `max`; only ranges `≥ min` count. When `from = target` the
/// step is zero and `from` itself is examined at every range.
pub fn first_entity(map: &Map, from: CellId, target: CellId, min: u8, max: u8) -> Option<CellId> {
    let grid = map.grid();
    let (dx, dy) = direction(grid, from, target);
    let mut current = grid.offset(from, dx, dy);
    let mut range = 1;
    while let Some(cell) = current {
        if !map.is_walkable(cell) || range > u32::from(max) {
            break;
        }
        if range >= u32::from(min) && map.occupant(cell).is_some() {
            return Some(cell);
        }
        current = grid.offset(cell, dx, dy);
        range += 1;
    }
    None
}

/// Laser line (§5.3): from the launch cell along its row or column toward the target, for the
/// attack's whole range.
fn laser_line(map: &Map, attack: &AttackGeometry, launch: CellId, target: CellId) -> AreaCells {
    let grid = map.grid();
    let (lx, ly) = xy(grid, launch);
    let (tx, ty) = xy(grid, target);
    let (dx, dy) = if lx == tx {
        (0, if ly > ty { -1 } else { 1 })
    } else if ly == ty {
        (if lx > tx { -1 } else { 1 }, 0)
    } else {
        return AreaCells::new();
    };
    let mut cells = AreaCells::new();
    for i in i32::from(attack.min_range)..=i32::from(attack.max_range) {
        let Some(cell) = grid.offset(launch, i * dx, i * dy) else {
            break;
        };
        if attack.needs_los && !map.is_walkable(cell) {
            break;
        }
        cells.push(cell);
    }
    cells
}

/// Offsets of a perpendicular line (§5.8): the target, then its two neighbours across the axis
/// from the launch cell; the target alone when neither axis is longer.
fn perpendicular_line(grid: &Grid, launch: CellId, target: CellId) -> &'static [(i32, i32)] {
    let (lx, ly) = xy(grid, launch);
    let (tx, ty) = xy(grid, target);
    match (tx - lx).abs().cmp(&(ty - ly).abs()) {
        Ordering::Greater => &[(0, 0), (0, -1), (0, 1)],
        Ordering::Less => &[(0, 0), (-1, 0), (1, 0)],
        Ordering::Equal => &[(0, 0)],
    }
}

/// Entities on the map with their cells, in ascending fight id (§5.6: the registry order).
fn entities_by_fid(map: &Map) -> Vec<(EntityId, CellId)> {
    let mut entities: Vec<(EntityId, CellId)> = map
        .grid()
        .cells()
        .filter_map(|cell| map.occupant(cell).map(|entity| (entity, cell)))
        .collect();
    entities.sort_by_key(|&(entity, _)| entity);
    entities
}

/// [`mask`] computed once per area (areas are looked up on every attack).
fn cached_mask(area: Area) -> &'static [(i32, i32)] {
    static MASKS: std::sync::OnceLock<Vec<Vec<(i32, i32)>>> = std::sync::OnceLock::new();
    const AREAS: [Area; 10] = [
        Area::Circle1,
        Area::Circle2,
        Area::Circle3,
        Area::Plus2,
        Area::Plus3,
        Area::X1,
        Area::X2,
        Area::X3,
        Area::Square1,
        Area::Square2,
    ];
    let masks = MASKS.get_or_init(|| AREAS.iter().map(|&a| mask(a)).collect());
    AREAS
        .iter()
        .position(|&a| a == area)
        .map_or(&[], |i| masks[i].as_slice())
}

/// Cells of an area (most areas have at most a dozen cells: kept on the stack).
pub type AreaCells = smallvec::SmallVec<[CellId; 16]>;

/// Offsets of a mask area, in order (§5.2); empty for the other areas.
fn mask(area: Area) -> Vec<(i32, i32)> {
    match area {
        Area::Circle1 => circle(1),
        Area::Circle2 => circle(2),
        Area::Circle3 => circle(3),
        Area::Plus2 => plus(2),
        Area::Plus3 => plus(3),
        Area::X1 => cross(1),
        Area::X2 => cross(2),
        Area::X3 => cross(3),
        Area::Square1 => square(1),
        Area::Square2 => square(2),
        _ => Vec::new(),
    }
}

/// Circle of radius `r`: centre, then rings of growing radius.
fn circle(r: i32) -> Vec<(i32, i32)> {
    let mut offsets = vec![(0, 0)];
    for s in 1..=r {
        offsets.extend((0..s).map(|i| (s - i, -i)));
        offsets.extend((0..s).map(|i| (-i, -(s - i))));
        offsets.extend((0..s).map(|i| (-(s - i), i)));
        offsets.extend((0..s).map(|i| (i, s - i)));
    }
    offsets
}

/// Plus of radius `r`: centre, then the four arms one step at a time.
fn plus(r: i32) -> Vec<(i32, i32)> {
    let mut offsets = vec![(0, 0)];
    for s in 1..=r {
        offsets.extend([(s, 0), (0, -s), (-s, 0), (0, s)]);
    }
    offsets
}

/// X of radius `r`: centre, then the four diagonals one step at a time.
fn cross(r: i32) -> Vec<(i32, i32)> {
    let mut offsets = vec![(0, 0)];
    for s in 1..=r {
        offsets.extend([(s, -s), (-s, -s), (-s, s), (s, s)]);
    }
    offsets
}

/// Square of half-size `r`: the circle of radius `r`, then the corners.
fn square(r: i32) -> Vec<(i32, i32)> {
    let mut offsets = circle(r);
    for d in 0..r {
        let run = 1..=r - d;
        offsets.extend(run.clone().map(|i| (r + 1 - i, -(d + i))));
        offsets.extend(run.clone().map(|i| (-(d + i), -(r + 1 - i))));
        offsets.extend(run.clone().map(|i| (-(r + 1 - i), d + i)));
        offsets.extend(run.map(|i| (d + i, r + 1 - i)));
    }
    offsets
}

#[cfg(test)]
mod tests {
    use leekwars_data::LaunchType;

    use super::*;
    use crate::geometry::test_util::*;

    const X: i32 = CENTRE.0;
    const Y: i32 = CENTRE.1;

    fn attack(area: Area, min: u8, max: u8, needs_los: bool) -> AttackGeometry {
        AttackGeometry {
            launch: LaunchType::Circle,
            min_range: min,
            max_range: max,
            needs_los,
            area,
        }
    }

    /// Everyone on team 0.
    fn one_team(_: EntityId) -> usize {
        0
    }

    /// Area cells as offsets from `target`.
    fn offsets(map: &Map, area: Area, launch: CellId, target: CellId) -> Vec<(i32, i32)> {
        let (tx, ty) = coords(target);
        area_cells(
            map,
            &attack(area, 1, 7, true),
            launch,
            target,
            None,
            &one_team,
        )
        .into_iter()
        .map(|cell| {
            let (x, y) = coords(cell);
            (x - tx, y - ty)
        })
        .collect()
    }

    #[test]
    fn mask_orders_match_the_spec() {
        let map = Map::new();
        let centre = c(X, Y);
        let of = |area| offsets(&map, area, centre, centre);
        let circle1 = vec![(0, 0), (1, 0), (0, -1), (-1, 0), (0, 1)];
        let circle2_ring = [
            (2, 0),
            (1, -1),
            (0, -2),
            (-1, -1),
            (-2, 0),
            (-1, 1),
            (0, 2),
            (1, 1),
        ];
        let circle2: Vec<_> = circle1.iter().copied().chain(circle2_ring).collect();
        let circle3_ring = [
            (3, 0),
            (2, -1),
            (1, -2),
            (0, -3),
            (-1, -2),
            (-2, -1),
            (-3, 0),
            (-2, 1),
            (-1, 2),
            (0, 3),
            (1, 2),
            (2, 1),
        ];
        let circle3: Vec<_> = circle2.iter().copied().chain(circle3_ring).collect();
        assert_eq!(of(Area::Circle1), circle1);
        assert_eq!(of(Area::Circle2), circle2);
        assert_eq!(of(Area::Circle3), circle3);
        assert_eq!(
            of(Area::Plus2),
            [
                (0, 0),
                (1, 0),
                (0, -1),
                (-1, 0),
                (0, 1),
                (2, 0),
                (0, -2),
                (-2, 0),
                (0, 2)
            ]
        );
        assert_eq!(of(Area::Plus3)[9..], [(3, 0), (0, -3), (-3, 0), (0, 3)]);
        assert_eq!(of(Area::X1), [(0, 0), (1, -1), (-1, -1), (-1, 1), (1, 1)]);
        assert_eq!(of(Area::X2)[5..], [(2, -2), (-2, -2), (-2, 2), (2, 2)]);
        assert_eq!(of(Area::X3).len(), 13);
        assert_eq!(
            of(Area::Square1),
            [
                (0, 0),
                (1, 0),
                (0, -1),
                (-1, 0),
                (0, 1),
                (1, -1),
                (-1, -1),
                (-1, 1),
                (1, 1)
            ]
        );
        let square2_corners = [
            (2, -1),
            (1, -2),
            (-1, -2),
            (-2, -1),
            (-2, 1),
            (-1, 2),
            (1, 2),
            (2, 1),
            (2, -2),
            (-2, -2),
            (-2, 2),
            (2, 2),
        ];
        let square2: Vec<_> = circle2.iter().copied().chain(square2_corners).collect();
        assert_eq!(of(Area::Square2), square2);
        assert_eq!(of(Area::Point), [(0, 0)]);
        assert!(of(Area::Other(99)).is_empty());
    }

    #[test]
    fn masks_skip_obstacles_and_the_outside() {
        let mut map = Map::new();
        block(&mut map, X + 1, Y);
        // Entities do not matter.
        map.place(EntityId(0), c(X, Y - 1));
        let centre = c(X, Y);
        assert_eq!(
            offsets(&map, Area::Circle1, centre, centre),
            [(0, 0), (0, -1), (-1, 0), (0, 1)]
        );
        // An obstacle target: excluded from a mask, kept by a single cell.
        let blocked = c(X + 1, Y);
        assert_eq!(offsets(&map, Area::Point, centre, blocked), [(0, 0)]);
        assert_eq!(offsets(&map, Area::X1, centre, blocked).len(), 4);
        // Corner cell 0 = (0,0) has a single neighbour, (1,0).
        let corner = c(0, 0);
        assert_eq!(
            offsets(&Map::new(), Area::Circle1, corner, corner),
            [(0, 0), (1, 0)]
        );
    }

    #[test]
    fn laser_line() {
        let mut map = Map::new();
        let launch = c(X, Y);
        let laser = |map: &Map, target: CellId, min, max, los| {
            area_cells(
                map,
                &attack(Area::LaserLine, min, max, los),
                launch,
                target,
                None,
                &one_team,
            )
            .to_vec()
        };
        // Extends past the target up to max range; entities do not stop it.
        map.place(EntityId(1), c(X + 3, Y));
        let east: Vec<_> = (2..=6).map(|i| c(X + i, Y)).collect();
        assert_eq!(laser(&map, c(X + 2, Y), 2, 6, true), east);
        // Direction from launch to target, all four ways.
        assert_eq!(
            laser(&map, c(X - 1, Y), 1, 2, true),
            [c(X - 1, Y), c(X - 2, Y)]
        );
        assert_eq!(
            laser(&map, c(X, Y - 4), 1, 2, true),
            [c(X, Y - 1), c(X, Y - 2)]
        );
        assert_eq!(
            laser(&map, c(X, Y + 4), 1, 2, true),
            [c(X, Y + 1), c(X, Y + 2)]
        );
        // Not aligned → empty; launch = target → south, including the launch cell at range 0.
        assert!(laser(&map, c(X + 1, Y + 1), 1, 5, true).is_empty());
        assert_eq!(laser(&map, launch, 0, 1, true), [launch, c(X, Y + 1)]);
        // An obstacle stops it with LoS; without LoS it is included and passed.
        block(&mut map, X + 4, Y);
        assert_eq!(laser(&map, c(X + 2, Y), 2, 6, true), east[..2]);
        assert_eq!(laser(&map, c(X + 2, Y), 2, 6, false), east);
        // The map edge stops it: (33,0) east reaches (34,0) only.
        let edge = c(33, 0);
        let cells = area_cells(
            &Map::new(),
            &attack(Area::LaserLine, 1, 5, true),
            edge,
            c(34, 0),
            None,
            &one_team,
        )
        .to_vec();
        assert_eq!(cells, [c(34, 0)]);
    }

    #[test]
    fn first_in_line() {
        let mut map = Map::new();
        let launch = c(X, Y);
        map.place(EntityId(0), launch);
        map.place(EntityId(1), c(X + 3, Y));
        map.place(EntityId(2), c(X + 5, Y));
        let area = |map: &Map, target, min, max| {
            area_cells(
                map,
                &attack(Area::FirstInline, min, max, true),
                launch,
                target,
                None,
                &one_team,
            )
            .to_vec()
        };
        // The target's distance does not matter, only its direction.
        assert_eq!(area(&map, c(X + 1, Y), 1, 7), [c(X + 3, Y)]);
        assert_eq!(area(&map, c(X + 1, Y), 4, 7), [c(X + 5, Y)]);
        assert!(area(&map, c(X + 1, Y), 1, 2).is_empty());
        // Stops at an obstacle.
        block(&mut map, X + 2, Y);
        assert!(area(&map, c(X + 1, Y), 1, 7).is_empty());
        // Diagonal stepping when not aligned: toward (2,1) steps (1,1), (2,2), …
        let mut map = Map::new();
        map.place(EntityId(1), c(X + 2, Y + 2));
        assert_eq!(area(&map, c(X + 2, Y + 1), 1, 7), [c(X + 2, Y + 2)]);
        // Launch = target: the launch cell itself is examined.
        map.place(EntityId(0), launch);
        assert_eq!(area(&map, launch, 1, 1), [launch]);
        assert!(area(&map, launch, 2, 1).is_empty());
    }

    #[test]
    fn enemies_and_allies_in_fid_order() {
        let mut map = Map::new();
        // Placed so that cell order differs from fid order.
        map.place(EntityId(3), c(1, 0));
        map.place(EntityId(0), c(20, 0));
        map.place(EntityId(2), c(5, 0));
        map.place(EntityId(1), c(30, 0));
        map.place(EntityId(4), c(10, 0));
        let team = |e: EntityId| usize::from(e.0 % 2);
        let area = |area, caster| {
            area_cells(
                &map,
                &attack(area, 1, 7, true),
                c(20, 0),
                c(0, 0),
                caster,
                &team,
            )
            .to_vec()
        };
        assert_eq!(
            area(Area::Allies, Some(EntityId(0))),
            [c(20, 0), c(5, 0), c(10, 0)]
        );
        assert_eq!(area(Area::Enemies, Some(EntityId(0))), [c(30, 0), c(1, 0)]);
        assert_eq!(
            area(Area::Enemies, Some(EntityId(1))),
            [c(20, 0), c(5, 0), c(10, 0)]
        );
        assert!(area(Area::Allies, None).is_empty());
        assert!(area(Area::Enemies, None).is_empty());

        struct Graal;
        impl Roster for Graal {
            fn team(&self, _: EntityId) -> usize {
                0
            }
            fn excluded_from_allies(&self, caster: EntityId, entity: EntityId) -> bool {
                caster == EntityId(0) && entity == EntityId(2)
            }
        }
        let cells = area_cells(
            &map,
            &attack(Area::Allies, 1, 7, true),
            c(20, 0),
            c(0, 0),
            Some(EntityId(0)),
            &Graal,
        )
        .to_vec();
        assert_eq!(cells, [c(20, 0), c(30, 0), c(1, 0), c(10, 0)]);
    }

    #[test]
    fn perpendicular_line_crosses_the_blow() {
        let mut map = Map::new();
        let area = Area::PerpendicularLine;
        let target = c(X, Y);
        let from = |map: &Map, dx, dy| offsets(map, area, c(X + dx, Y + dy), target);
        for side in [-1, 1] {
            assert_eq!(from(&map, side, 0), [(0, 0), (0, -1), (0, 1)]);
            assert_eq!(from(&map, 0, side), [(0, 0), (-1, 0), (1, 0)]);
        }
        // The longer axis decides; none on a diagonal or on oneself.
        assert_eq!(from(&map, 3, 1), [(0, 0), (0, -1), (0, 1)]);
        assert_eq!(from(&map, 1, 1), [(0, 0)]);
        assert_eq!(from(&map, 0, 0), [(0, 0)]);
        // As for the masks, cells that are not walkable are left out.
        block(&mut map, X, Y - 1);
        assert_eq!(from(&map, 1, 0), [(0, 0), (0, 1)]);
    }

    #[test]
    fn factors() {
        let grid = Grid::standard();
        let target = c(X, Y);
        let f = |area, dx, dy| area_factor(area, target, c(X + dx, Y + dy), grid);
        assert_eq!(f(Area::Circle3, 0, 0), 1.0);
        assert_eq!(f(Area::Circle3, 1, 0), 0.8);
        assert_eq!(f(Area::Circle3, -1, 1), 0.6);
        assert_eq!(f(Area::Circle3, 0, 3), 0.3999999999999999);
        assert_eq!(f(Area::Square2, 2, 2), 0.19999999999999996);
        assert_eq!(f(Area::Point, 0, 0), 1.0);
        assert_eq!(f(Area::PerpendicularLine, 0, 1), 0.8);
        for area in [
            Area::LaserLine,
            Area::FirstInline,
            Area::Allies,
            Area::Enemies,
        ] {
            assert_eq!(f(area, 3, 0), 1.0);
        }
    }
}
