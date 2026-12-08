//! Launch types and range (§3).

use leekwars_data::LaunchType;

use super::{AttackGeometry, attack_line_of_sight, xy};
use crate::grid::{CellId, Grid};
use crate::map::Map;

/// Launch-type bit: same row or column.
const LINE: i64 = 1;
/// Launch-type bit: exact diagonal.
const DIAGONAL: i64 = 2;
/// Launch-type bit: neither line nor diagonal.
const OTHER: i64 = 4;

/// Whether `to` is within range of `from` for a launch type (`verifyRange`, §3.2).
///
/// The distance is Manhattan and must lie in `min..=max`; the cell's category (line,
/// diagonal or other) must be allowed by the launch type's bit mask. The same cell is always
/// accepted when the distance bounds allow it (`min = 0`). Obstacles and entities are not
/// looked at. Unknown launch codes ([`LaunchType::Other`]) are used as raw bit masks.
pub fn in_range(
    grid: &Grid,
    launch: LaunchType,
    min: u8,
    max: u8,
    from: CellId,
    to: CellId,
) -> bool {
    let (fx, fy) = xy(grid, from);
    let (tx, ty) = xy(grid, to);
    let (dx, dy) = (fx - tx, fy - ty);
    let distance = dx.abs() + dy.abs();
    if distance > i32::from(max) || distance < i32::from(min) {
        return false;
    }
    if from == to {
        return true;
    }
    let bits = i64::from(launch);
    let line = dx == 0 || dy == 0;
    let diagonal = dx.abs() == dy.abs();
    if line && bits & LINE == 0 {
        return false;
    }
    if diagonal && bits & DIAGONAL == 0 {
        return false;
    }
    if !line && !diagonal && bits & OTHER == 0 {
        return false;
    }
    true
}

/// Whether an attack may be used from `from` on `to` (`canUseAttack`, §3.1): range and launch
/// type (§3.2), then the attack's line of sight (§4.1, which ignores the caster's cell and,
/// for a first-in-line area, the first entity on the way).
///
/// Signature note: the spec's check needs the attack's area (first-in-line changes the line
/// of sight), so the attack is passed whole as an [`AttackGeometry`].
///
/// This is the shared check only: chips additionally require a walkable target (§6.2) and
/// summons an available one (§7.1); callers add those.
pub fn can_target(map: &Map, attack: &AttackGeometry, from: CellId, to: CellId) -> bool {
    in_range(
        map.grid(),
        attack.launch,
        attack.min_range,
        attack.max_range,
        from,
        to,
    ) && attack_line_of_sight(map, attack, from, to)
}

#[cfg(test)]
mod tests {
    use leekwars_data::{Area, LaunchType};

    use super::*;
    use crate::geometry::test_util::*;
    use crate::map::EntityId;

    /// Which of the probe offsets from the centre each launch type accepts, for range 0..=10.
    /// Probes: same cell, line (3,0), line (0,−2), diagonal (2,2), diagonal (−1,1),
    /// other (2,1), other (−3,1).
    fn probe(launch: LaunchType, min: u8) -> Vec<bool> {
        let grid = Grid::standard();
        let from = c(CENTRE.0, CENTRE.1);
        [(0, 0), (3, 0), (0, -2), (2, 2), (-1, 1), (2, 1), (-3, 1)]
            .iter()
            .map(|&(dx, dy)| {
                let to = c(CENTRE.0 + dx, CENTRE.1 + dy);
                in_range(grid, launch, min, 10, from, to)
            })
            .collect()
    }

    #[test]
    fn launch_types() {
        let (t, f) = (true, false);
        assert_eq!(probe(LaunchType::Line, 1), [f, t, t, f, f, f, f]);
        assert_eq!(probe(LaunchType::Diagonal, 1), [f, f, f, t, t, f, f]);
        assert_eq!(probe(LaunchType::Star, 1), [f, t, t, t, t, f, f]);
        assert_eq!(probe(LaunchType::StarInverted, 1), [f, f, f, f, f, t, t]);
        assert_eq!(
            probe(LaunchType::DiagonalInverted, 1),
            [f, t, t, f, f, t, t]
        );
        assert_eq!(probe(LaunchType::LineInverted, 1), [f, f, f, t, t, t, t]);
        assert_eq!(probe(LaunchType::Circle, 1), [f, t, t, t, t, t, t]);
        // Same cell with min 0: always accepted, whatever the type.
        for &launch in LaunchType::VARIANTS {
            assert!(probe(launch, 0)[0], "{launch:?}");
        }
        // Unknown codes are raw masks: 9 = line + 8.
        assert_eq!(probe(LaunchType::Other(9), 1), [f, t, t, f, f, f, f]);
    }

    #[test]
    fn distance_bounds() {
        let grid = Grid::standard();
        let from = c(CENTRE.0, CENTRE.1);
        let at = |dx| c(CENTRE.0 + dx, CENTRE.1);
        assert!(!in_range(grid, LaunchType::Line, 2, 5, from, at(1)));
        assert!(in_range(grid, LaunchType::Line, 2, 5, from, at(2)));
        assert!(in_range(grid, LaunchType::Line, 2, 5, from, at(5)));
        assert!(!in_range(grid, LaunchType::Line, 2, 5, from, at(6)));
        // Diagonal (3,3) is at distance 6.
        let diag = c(CENTRE.0 + 3, CENTRE.1 + 3);
        assert!(!in_range(grid, LaunchType::Circle, 0, 5, from, diag));
        assert!(in_range(grid, LaunchType::Circle, 0, 6, from, diag));
        // Obstacles are irrelevant to range.
        assert!(!in_range(grid, LaunchType::Circle, 1, 0, from, at(0)));
    }

    #[test]
    fn can_target_combines_range_and_los() {
        let mut map = Map::new();
        let from = c(CENTRE.0, CENTRE.1);
        let to = c(CENTRE.0 + 4, CENTRE.1);
        map.place(EntityId(0), from);
        map.place(EntityId(1), to);
        let mut attack = AttackGeometry {
            launch: LaunchType::Line,
            min_range: 1,
            max_range: 5,
            needs_los: true,
            area: Area::Point,
        };
        assert!(can_target(&map, &attack, from, to));
        block(&mut map, CENTRE.0 + 2, CENTRE.1);
        assert!(!can_target(&map, &attack, from, to));
        attack.needs_los = false;
        assert!(can_target(&map, &attack, from, to));
        attack.max_range = 3;
        assert!(!can_target(&map, &attack, from, to));
    }
}
