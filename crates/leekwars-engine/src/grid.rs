//! Static geometry of the fight map.
//!
//! The map is a diamond of `(2·w − 1)·h − (w − 1)` cells numbered row by row in the screen
//! layout (rows of `w` and `w − 1` cells alternate). Each cell also has square-grid
//! coordinates `(x, y)` in which the four neighbours are `(x ± 1, y)` and `(x, y ± 1)`, and the
//! distance between cells is the Manhattan distance. Fights always use the 18 × 18 map
//! ([`Grid::standard`], 613 cells).

use std::sync::OnceLock;

/// Width and height of the fight map.
pub const SIZE: u16 = 18;
/// Number of cells of the fight map.
pub const CELL_COUNT: usize = cell_count(SIZE, SIZE);

const fn cell_count(width: u16, height: u16) -> usize {
    let (w, h) = (width as usize, height as usize);
    (2 * w - 1) * h - (w - 1)
}

/// A cell number, as in fight logs and LeekScript.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CellId(pub u16);

impl CellId {
    /// The cell number as an index.
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// One of the four neighbour directions.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Direction {
    /// Up-right on screen.
    North,
    /// Down-right on screen.
    East,
    /// Down-left on screen.
    South,
    /// Up-left on screen.
    West,
}

impl Direction {
    /// All four directions.
    pub const ALL: [Direction; 4] = [
        Direction::North,
        Direction::East,
        Direction::South,
        Direction::West,
    ];
}

/// Geometry of one cell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CellGeometry {
    /// Square-grid x coordinate.
    pub x: i16,
    /// Square-grid y coordinate.
    pub y: i16,
    neighbours: [bool; 4],
}

/// The map's geometry.
#[derive(Clone, Debug)]
pub struct Grid {
    width: u16,
    height: u16,
    cells: Vec<CellGeometry>,
    min: (i16, i16),
    max: (i16, i16),
    /// Cell at each `(x, y)` of the bounding square, column-major.
    by_coordinates: Vec<Option<CellId>>,
    /// Neighbours at `(0, +1)`, `(−1, 0)`, `(0, −1)`, `(+1, 0)` (path search order).
    search_neighbours: Vec<[Option<CellId>; 4]>,
}

impl Grid {
    /// The 18 × 18 fight map, computed once.
    pub fn standard() -> &'static Grid {
        static GRID: OnceLock<Grid> = OnceLock::new();
        GRID.get_or_init(|| Grid::new(SIZE, SIZE))
    }

    /// Geometry of a `width` × `height` map.
    pub fn new(width: u16, height: u16) -> Grid {
        let w = i32::from(width);
        let h = i32::from(height);
        let row = 2 * w - 1;
        let count = cell_count(width, height);
        let cells: Vec<CellGeometry> = (0..count as i32)
            .map(|id| {
                let (column, line) = (id % row, id / row);
                let (mut north, mut east, mut south, mut west) = (true, true, true, true);
                if line == 0 && column < w {
                    north = false;
                    west = false;
                } else if line + 1 == h && column >= w {
                    east = false;
                    south = false;
                }
                if column == 0 {
                    south = false;
                    west = false;
                } else if column + 1 == w {
                    north = false;
                    east = false;
                }
                let y = line - column % w;
                let x = (id - (w - 1) * y) / w;
                CellGeometry {
                    x: x as i16,
                    y: y as i16,
                    neighbours: [north, east, south, west],
                }
            })
            .collect();
        let min = (
            cells.iter().map(|c| c.x).min().unwrap_or(0),
            cells.iter().map(|c| c.y).min().unwrap_or(0),
        );
        let max = (
            cells.iter().map(|c| c.x).max().unwrap_or(0),
            cells.iter().map(|c| c.y).max().unwrap_or(0),
        );
        let columns = (max.0 - min.0 + 1) as usize;
        let rows = (max.1 - min.1 + 1) as usize;
        let mut by_coordinates = vec![None; columns * rows];
        for (id, cell) in cells.iter().enumerate() {
            let slot = (cell.x - min.0) as usize * rows + (cell.y - min.1) as usize;
            by_coordinates[slot] = Some(CellId(id as u16));
        }
        let mut grid = Grid {
            width,
            height,
            cells,
            min,
            max,
            by_coordinates,
            search_neighbours: Vec::new(),
        };
        grid.search_neighbours = (0..grid.cells.len())
            .map(|i| {
                let c = CellId(i as u16);
                [(0, 1), (-1, 0), (0, -1), (1, 0)].map(|(dx, dy)| grid.offset(c, dx, dy))
            })
            .collect();
        grid
    }

    /// Neighbours at `(0, +1)`, `(−1, 0)`, `(0, −1)`, `(+1, 0)` — south, west, north, east, the
    /// path search order (precomputed).
    pub fn search_neighbours(&self, cell: CellId) -> &[Option<CellId>; 4] {
        &self.search_neighbours[cell.index()]
    }

    /// Width parameter.
    pub fn width(&self) -> u16 {
        self.width
    }

    /// Height parameter.
    pub fn height(&self) -> u16 {
        self.height
    }

    /// Number of cells.
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// Whether the grid has no cell.
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// The cell with this number, if it exists (negative or too large numbers give `None`).
    pub fn cell(&self, number: i32) -> Option<CellId> {
        usize::try_from(number)
            .ok()
            .filter(|&n| n < self.cells.len())
            .map(|n| CellId(n as u16))
    }

    /// Geometry of a cell.
    pub fn geometry(&self, cell: CellId) -> CellGeometry {
        self.cells[cell.index()]
    }

    /// The cell at square-grid coordinates `(x, y)`.
    pub fn at(&self, x: i32, y: i32) -> Option<CellId> {
        let (min, max) = (self.min, self.max);
        if x < i32::from(min.0)
            || x > i32::from(max.0)
            || y < i32::from(min.1)
            || y > i32::from(max.1)
        {
            return None;
        }
        let rows = (max.1 - min.1 + 1) as usize;
        let slot = (x - i32::from(min.0)) as usize * rows + (y - i32::from(min.1)) as usize;
        self.by_coordinates[slot]
    }

    /// The cell at offset `(dx, dy)` from `cell`.
    pub fn offset(&self, cell: CellId, dx: i32, dy: i32) -> Option<CellId> {
        let g = self.geometry(cell);
        self.at(i32::from(g.x) + dx, i32::from(g.y) + dy)
    }

    /// The neighbour of `cell` in a direction, if any.
    pub fn neighbour(&self, cell: CellId, direction: Direction) -> Option<CellId> {
        let g = self.geometry(cell);
        let w = i32::from(self.width);
        let id = i32::from(cell.0);
        let (exists, target) = match direction {
            Direction::North => (g.neighbours[0], id - w + 1),
            Direction::East => (g.neighbours[1], id + w),
            Direction::South => (g.neighbours[2], id + w - 1),
            Direction::West => (g.neighbours[3], id - w),
        };
        if exists { self.cell(target) } else { None }
    }

    /// Manhattan distance between two cells.
    pub fn distance(&self, a: CellId, b: CellId) -> u32 {
        let (a, b) = (self.geometry(a), self.geometry(b));
        (a.x - b.x).unsigned_abs() as u32 + (a.y - b.y).unsigned_abs() as u32
    }

    /// Every cell, in number order.
    pub fn cells(&self) -> impl Iterator<Item = CellId> + '_ {
        (0..self.cells.len()).map(|i| CellId(i as u16))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_size() {
        let grid = Grid::standard();
        assert_eq!(grid.len(), 613);
        assert_eq!(CELL_COUNT, 613);
        assert_eq!(grid.cell(613), None);
        assert_eq!(grid.cell(-1), None);
    }

    #[test]
    fn coordinates_are_a_bijection() {
        let grid = Grid::standard();
        for cell in grid.cells() {
            let g = grid.geometry(cell);
            assert_eq!(grid.at(i32::from(g.x), i32::from(g.y)), Some(cell));
        }
    }

    #[test]
    fn neighbours_are_unit_steps_and_symmetric() {
        let grid = Grid::standard();
        let opposite = |d| match d {
            Direction::North => Direction::South,
            Direction::South => Direction::North,
            Direction::East => Direction::West,
            Direction::West => Direction::East,
        };
        let mut links = 0;
        for cell in grid.cells() {
            for d in Direction::ALL {
                if let Some(n) = grid.neighbour(cell, d) {
                    assert_eq!(grid.distance(cell, n), 1, "{cell:?} {d:?}");
                    assert_eq!(grid.neighbour(n, opposite(d)), Some(cell));
                    links += 1;
                }
            }
            // Every unit-distance cell is a neighbour in some direction.
            let g = grid.geometry(cell);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if let Some(n) = grid.at(i32::from(g.x) + dx, i32::from(g.y) + dy) {
                    assert!(
                        Direction::ALL
                            .iter()
                            .any(|&d| grid.neighbour(cell, d) == Some(n))
                    );
                }
            }
        }
        assert!(links > 2000);
    }
}
