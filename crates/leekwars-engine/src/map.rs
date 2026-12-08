//! Per-fight map state: obstacles, occupancy, connected components.

use crate::grid::{CELL_COUNT, CellId, Direction, Grid};

/// Fight-local entity id (`fId` in logs: the index in the fight's entity list).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct EntityId(pub u16);

/// What occupies a cell as an obstacle.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Obstacle {
    /// Obstacle kind (visual).
    pub kind: i16,
    /// Size: `1` (one cell) or `2` (2 × 2 block, on its anchor cell); the other cells of a
    /// 2 × 2 block hold `-1`, `-2`, `-3`; `0` on a free cell.
    pub size: i8,
}

/// Map state of one fight. Plain data: cloning copies it.
#[derive(Clone, Debug)]
pub struct Map {
    grid: &'static Grid,
    walkable: [bool; CELL_COUNT],
    obstacles: [Obstacle; CELL_COUNT],
    occupants: [Option<EntityId>; CELL_COUNT],
    components: [u16; CELL_COUNT],
    /// Map theme drawn at generation (or imposed by the context).
    pub theme: i32,
    /// Fixed map id (`0` for a random map).
    pub id: u32,
}

impl Map {
    /// An empty standard map.
    pub fn new() -> Self {
        Map {
            grid: Grid::standard(),
            walkable: [true; CELL_COUNT],
            obstacles: [Obstacle::default(); CELL_COUNT],
            occupants: [None; CELL_COUNT],
            components: [0; CELL_COUNT],
            theme: 0,
            id: 0,
        }
    }

    /// The geometry.
    pub fn grid(&self) -> &'static Grid {
        self.grid
    }

    /// Whether a cell can be walked on (no obstacle).
    pub fn is_walkable(&self, cell: CellId) -> bool {
        self.walkable[cell.index()]
    }

    /// Whether a cell is free: walkable and unoccupied.
    pub fn is_available(&self, cell: CellId) -> bool {
        self.walkable[cell.index()] && self.occupants[cell.index()].is_none()
    }

    /// The obstacle on a cell.
    pub fn obstacle(&self, cell: CellId) -> Obstacle {
        self.obstacles[cell.index()]
    }

    /// Puts an obstacle on a cell (making it unwalkable).
    pub fn set_obstacle(&mut self, cell: CellId, obstacle: Obstacle) {
        self.walkable[cell.index()] = false;
        self.obstacles[cell.index()] = obstacle;
    }

    /// Removes the obstacle anchored on `cell` (with the rest of its 2 × 2 block). Does nothing
    /// if `cell` is not an anchor.
    pub fn remove_obstacle(&mut self, cell: CellId) {
        let size = self.obstacles[cell.index()].size;
        if size <= 0 {
            return;
        }
        if size == 2 {
            let grid = self.grid;
            let east = grid.neighbour(cell, Direction::East);
            let south = grid.neighbour(cell, Direction::South);
            let south_east = south.and_then(|s| grid.neighbour(s, Direction::East));
            for part in [east, south, south_east].into_iter().flatten() {
                self.clear(part);
            }
        }
        self.clear(cell);
    }

    fn clear(&mut self, cell: CellId) {
        self.obstacles[cell.index()] = Obstacle::default();
        self.walkable[cell.index()] = true;
    }

    /// Anchor cells of obstacles with their size, in cell order (what the fight log lists).
    pub fn obstacle_anchors(&self) -> impl Iterator<Item = (CellId, i8)> + '_ {
        self.grid
            .cells()
            .filter(|&c| !self.walkable[c.index()] && self.obstacles[c.index()].size > 0)
            .map(|c| (c, self.obstacles[c.index()].size))
    }

    /// The entity on a cell.
    pub fn occupant(&self, cell: CellId) -> Option<EntityId> {
        self.occupants[cell.index()]
    }

    /// Puts an entity on a cell.
    pub fn place(&mut self, entity: EntityId, cell: CellId) {
        self.occupants[cell.index()] = Some(entity);
    }

    /// Frees a cell.
    pub fn vacate(&mut self, cell: CellId) {
        self.occupants[cell.index()] = None;
    }

    /// Connected component of a cell (cells of the same nature — walkable or not — joined by
    /// neighbours of that nature). Valid after [`Map::compute_components`].
    pub fn component(&self, cell: CellId) -> u16 {
        self.components[cell.index()]
    }

    /// Numbers the connected components (depth-first, cells in number order).
    pub fn compute_components(&mut self) {
        let grid = self.grid;
        self.components = [0; CELL_COUNT];
        let mut next = 0u16;
        let mut stack: Vec<CellId> = Vec::new();
        for start in grid.cells() {
            if self.components[start.index()] != 0 {
                continue;
            }
            next += 1;
            let nature = self.walkable[start.index()];
            self.components[start.index()] = next;
            stack.push(start);
            while let Some(cell) = stack.pop() {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let Some(n) = grid.offset(cell, dx, dy) else {
                        continue;
                    };
                    if self.walkable[n.index()] != nature || self.components[n.index()] != 0 {
                        continue;
                    }
                    self.components[n.index()] = next;
                    stack.push(n);
                }
            }
        }
    }
}

impl Default for Map {
    fn default() -> Self {
        Map::new()
    }
}
