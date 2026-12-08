//! Field functions (fight functions §6) and `lineOfSight` (§7.5).

use leekwars_engine::geometry;
use leekwars_engine::grid::CellId;

use super::{Api, Interrupt, Meter};
use crate::search;

/// Cost per searched cell beyond the free ones (`getPath`, `getPathLength`).
pub const SEARCHED_CELL_COST: i64 = 20;

/// The third argument of `lineOfSight`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LosIgnore {
    /// Missing, null or anything else: self's cell.
    Default,
    /// A number: that entity's cell (self's cell not added).
    Entity(i32),
    /// An array: self's cell, then each listed entity's cell (non-numbers already dropped).
    Entities(Vec<i32>),
}

impl Api<'_, '_> {
    fn xy(&self, c: CellId) -> (i32, i32) {
        search::xy(&self.fight.map, c)
    }

    /// `getCellDistance`: −1 if either cell is invalid.
    pub fn get_cell_distance(&self, a: i32, b: i32) -> i32 {
        match (self.cell(a), self.cell(b)) {
            (Some(a), Some(b)) => self.fight.map.grid().distance(a, b) as i32,
            _ => -1,
        }
    }

    /// `getDistance`: Euclidean, −1.0 if either cell is invalid.
    pub fn get_distance(&self, a: i32, b: i32) -> f64 {
        match (self.cell(a), self.cell(b)) {
            (Some(a), Some(b)) => {
                let ((ax, ay), (bx, by)) = (self.xy(a), self.xy(b));
                f64::from((ax - bx) * (ax - bx) + (ay - by) * (ay - by)).sqrt()
            }
            _ => -1.0,
        }
    }

    /// `getCellX`.
    pub fn get_cell_x(&self, c: i32) -> Option<i32> {
        let w = i32::from(self.fight.map.grid().width());
        self.cell(c).map(|c| self.xy(c).0 - (w - 1))
    }

    /// `getCellY`.
    pub fn get_cell_y(&self, c: i32) -> Option<i32> {
        self.cell(c).map(|c| self.xy(c).1)
    }

    /// `getCellFromXY`.
    pub fn get_cell_from_xy(&self, x: i32, y: i32) -> Option<i32> {
        let w = i32::from(self.fight.map.grid().width());
        search::at(&self.fight.map, x.wrapping_add(w - 1), y).map(|c| i32::from(c.0))
    }

    /// `getCellContent`: −1 invalid, 2 obstacle, 1 entity, 0 empty.
    pub fn get_cell_content(&self, c: i32) -> i32 {
        match self.cell(c) {
            None => -1,
            Some(c) if !self.fight.map.is_walkable(c) => 2,
            Some(c) if self.fight.map.occupant(c).is_some() => 1,
            Some(_) => 0,
        }
    }

    /// `isEmptyCell`.
    pub fn is_empty_cell(&self, c: i32) -> bool {
        self.cell(c).is_some_and(|c| self.fight.map.is_available(c))
    }

    /// `isObstacle`: true for an invalid cell.
    pub fn is_obstacle(&self, c: i32) -> bool {
        self.cell(c).is_none_or(|c| !self.fight.map.is_walkable(c))
    }

    /// `isEntity`, `isLeek`.
    pub fn is_entity(&self, c: i32) -> bool {
        self.cell(c)
            .is_some_and(|c| self.fight.map.occupant(c).is_some())
    }

    /// `getEntityOnCell`, `getLeekOnCell`: −1 when none.
    pub fn get_entity_on_cell(&self, c: i32) -> i32 {
        self.cell(c)
            .and_then(|c| self.fight.map.occupant(c))
            .map_or(-1, super::fid)
    }

    /// `isOnSameLine`.
    pub fn is_on_same_line(&self, a: i32, b: i32) -> bool {
        match (self.cell(a), self.cell(b)) {
            (Some(a), Some(b)) => {
                let ((ax, ay), (bx, by)) = (self.xy(a), self.xy(b));
                ax == bx || ay == by
            }
            _ => false,
        }
    }

    /// `getObstacles`: every non-walkable cell, ascending.
    pub fn get_obstacles(&self) -> Vec<i32> {
        let map = &self.fight.map;
        map.grid()
            .cells()
            .filter(|&c| !map.is_walkable(c))
            .map(|c| i32::from(c.0))
            .collect()
    }

    /// `getMapType`.
    pub fn get_map_type(&self) -> i32 {
        self.fight.map.theme + 2
    }

    fn cells_of(&self, ids: &[i32]) -> Vec<CellId> {
        ids.iter().filter_map(|&c| self.cell(c)).collect()
    }

    fn search_path(
        &mut self,
        a: CellId,
        b: CellId,
        ignore: Option<&[i32]>,
        meter: &mut dyn Meter,
    ) -> Result<Option<Vec<CellId>>, Interrupt> {
        let grid = self.fight.map.grid();
        let d = i64::from(grid.distance(a, b));
        meter.charge(SEARCHED_CELL_COST * d * d)?;
        let ignored = match ignore {
            Some(list) => {
                meter.charge(list.len() as i64)?;
                self.cells_of(list)
            }
            None => Vec::new(),
        };
        let mut searched = 0;
        let path = search::astar(&self.fight.map, a, &[b], &ignored, &mut searched);
        self.fight.searched_cells += searched;
        meter.charge(SEARCHED_CELL_COST * (searched as i64 - d * d).max(0))?;
        Ok(path)
    }

    /// `getPathLength(c1, c2[, ignored cells])`.
    pub fn get_path_length(
        &mut self,
        a: i32,
        b: i32,
        ignore: Option<&[i32]>,
        meter: &mut dyn Meter,
    ) -> Result<Option<i32>, Interrupt> {
        meter.charge(100)?;
        let (Some(a), Some(b)) = (self.cell(a), self.cell(b)) else {
            return Ok(None);
        };
        if a == b {
            return Ok(Some(0));
        }
        Ok(self
            .search_path(a, b, ignore, meter)?
            .map(|p| p.len() as i32))
    }

    /// `getPath(c1, c2[, ignored cells])`.
    pub fn get_path(
        &mut self,
        a: i32,
        b: i32,
        ignore: Option<&[i32]>,
        meter: &mut dyn Meter,
    ) -> Result<Option<Vec<i32>>, Interrupt> {
        let (Some(a), Some(b)) = (self.cell(a), self.cell(b)) else {
            return Ok(None);
        };
        if a == b {
            return Ok(Some(Vec::new()));
        }
        Ok(self
            .search_path(a, b, ignore, meter)?
            .map(|p| p.into_iter().map(|c| i32::from(c.0)).collect()))
    }

    /// `lineOfSight(start, end[, ignore])`: `None` if a cell is invalid.
    pub fn line_of_sight(&self, a: i32, b: i32, ignore: &LosIgnore) -> Option<bool> {
        let (a, b) = (self.cell(a)?, self.cell(b)?);
        let entity_cell = |e: i32| self.entity_id(e).and_then(|id| self.fight.entity(id).cell);
        let my_cell = self.fight.entity(self.actor.me).cell;
        let ignored: Vec<CellId> = match ignore {
            LosIgnore::Default => my_cell.into_iter().collect(),
            LosIgnore::Entity(e) => entity_cell(*e).into_iter().collect(),
            LosIgnore::Entities(list) => my_cell
                .into_iter()
                .chain(list.iter().filter_map(|&e| entity_cell(e)))
                .collect(),
        };
        Some(geometry::line_of_sight(&self.fight.map, a, b, &ignored))
    }
}
