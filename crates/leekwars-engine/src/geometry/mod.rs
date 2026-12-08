//! Attack and movement geometry: launch types and range, line of sight, areas of effect,
//! forced-movement destinations and path searches.
//!
//! Everything here follows the rules specification `docs/rules/attacks.md` (§1, §3, §4, §5,
//! §10, §11); section numbers in the documentation refer to it. All functions are pure: they
//! read the [`Map`](crate::map::Map) and never change it.

mod area;
mod forced;
mod los;
mod path;
mod range;

pub use area::{AreaCells, Roster, area_cells, area_factor, first_entity};
pub use forced::{attract_destination, push_destination, repel_destination};
pub use los::{attack_line_of_sight, line_of_sight};
pub use path::{PathSearch, astar_path, astar_search, reachable_cells};
pub use range::{can_target, in_range};

use leekwars_data::{Area, Chip, LaunchType, Weapon};

use crate::grid::{CellId, Grid};

/// The geometric properties of a weapon or chip: everything range, line of sight and areas
/// depend on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AttackGeometry {
    /// Which cells around the caster may be targeted (§3.2).
    pub launch: LaunchType,
    /// Minimum Manhattan distance to the target.
    pub min_range: u8,
    /// Maximum Manhattan distance to the target.
    pub max_range: u8,
    /// Whether a line of sight to the target is required (§4).
    pub needs_los: bool,
    /// Area of effect (§5).
    pub area: Area,
}

impl From<&Weapon> for AttackGeometry {
    fn from(weapon: &Weapon) -> Self {
        AttackGeometry {
            launch: weapon.launch_type,
            min_range: weapon.range.min,
            max_range: weapon.range.max,
            needs_los: weapon.los,
            area: weapon.area,
        }
    }
}

impl From<&Chip> for AttackGeometry {
    fn from(chip: &Chip) -> Self {
        AttackGeometry {
            launch: chip.launch_type,
            min_range: chip.range.min,
            max_range: chip.range.max,
            needs_los: chip.los,
            area: chip.area,
        }
    }
}

/// Square-grid coordinates of a cell, widened for arithmetic.
fn xy(grid: &Grid, cell: CellId) -> (i32, i32) {
    let g = grid.geometry(cell);
    (i32::from(g.x), i32::from(g.y))
}

/// Per-axis signs of `to − from` (each −1, 0 or +1).
fn direction(grid: &Grid, from: CellId, to: CellId) -> (i32, i32) {
    let (fx, fy) = xy(grid, from);
    let (tx, ty) = xy(grid, to);
    ((tx - fx).signum(), (ty - fy).signum())
}

#[cfg(test)]
mod test_util {
    use crate::grid::{CellId, Grid};
    use crate::map::{Map, Obstacle};

    /// The cell at `(x, y)` on the standard grid (panics outside the map).
    pub fn c(x: i32, y: i32) -> CellId {
        Grid::standard()
            .at(x, y)
            .unwrap_or_else(|| panic!("no cell at ({x}, {y})"))
    }

    /// Square-grid coordinates of a cell.
    pub fn coords(cell: CellId) -> (i32, i32) {
        super::xy(Grid::standard(), cell)
    }

    /// Puts a one-cell obstacle at `(x, y)`.
    pub fn block(map: &mut Map, x: i32, y: i32) {
        map.set_obstacle(c(x, y), Obstacle { kind: 1, size: 1 });
    }

    /// The centre cell of the standard map.
    pub const CENTRE: (i32, i32) = (17, 0);
}

#[cfg(test)]
mod tests {
    use super::test_util::*;
    use crate::grid::CellId;

    #[test]
    fn centre_is_cell_306() {
        assert_eq!(c(CENTRE.0, CENTRE.1), CellId(306));
        assert_eq!(coords(CellId(0)), (0, 0));
        assert_eq!(coords(CellId(17)), (17, -17));
        assert_eq!(coords(CellId(612)), (34, 0));
    }
}
