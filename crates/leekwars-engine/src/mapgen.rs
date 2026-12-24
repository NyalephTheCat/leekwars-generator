//! Random map generation and initial placement.
//!
//! The draw sequence is part of the rules: the obstacle count, then for every obstacle a cell,
//! a size and a kind; then a cell for every entity, team by team; the whole map is drawn again
//! (up to 63 times) until every placed entity can reach the others; finally the map theme is
//! drawn — always, even when the context imposes a theme, so later draws stay aligned.

use leekwars_data::{EntityType, FightContext, FightType};

use crate::grid::{CellId, Direction, Grid};
use crate::map::{EntityId, Map, Obstacle};
use crate::rng::FightRng;

/// Maximum number of map attempts.
const MAX_ATTEMPTS: u32 = 63;
/// Random cell draws give up after this many retries.
const MAX_CELL_RETRIES: u32 = 64;

/// An entity to place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    /// The entity.
    pub entity: EntityId,
    /// Its type (chests and turrets have their own placement rules).
    pub kind: EntityType,
    /// Its own cell on a fixed map.
    pub cell: Option<CellId>,
    /// Starts dead (not placed on fixed maps).
    pub dead: bool,
}

/// A fixed map (boss arenas): obstacles by id, the map's own theme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedMap {
    /// Map id.
    pub id: u32,
    /// Obstacles: anchor cell and obstacle id, in placement order.
    pub obstacles: Vec<(CellId, i32)>,
    /// Theme the map imposes.
    pub theme: i32,
}

/// What to generate.
#[derive(Clone, Copy, Debug)]
pub struct MapRequest<'a> {
    /// Fight type (battle royale and chest hunt place entities differently).
    pub fight_type: FightType,
    /// Fight context (test and tournament fights impose the theme).
    pub context: FightContext,
    /// Entities to place, team by team, in team order.
    pub teams: &'a [Vec<Placement>],
}

/// A generated map and where everyone stands.
#[derive(Clone, Debug)]
pub struct GeneratedMap {
    /// The map.
    pub map: Map,
    /// Cell of each entity (`None` if no cell could be found), in placement order.
    pub cells: Vec<(EntityId, Option<CellId>)>,
    /// Obstacles drawn per attempt.
    pub obstacle_count: i32,
    /// Attempts needed (1 when the first map was connected).
    pub attempts: u32,
}

/// Draws a random map and places the entities.
pub fn generate(rng: &mut FightRng, request: &MapRequest<'_>) -> GeneratedMap {
    let grid = Grid::standard();
    let obstacle_count = rng.int(30, 80);
    let mut attempts = 0;
    let (mut map, cells) = loop {
        attempts += 1;
        let mut map = Map::new();
        put_obstacles(rng, &mut map, obstacle_count);
        let cells = place_entities(rng, &mut map, request);
        let placed: Vec<CellId> = cells.iter().filter_map(|&(_, c)| c).collect();
        if map.connects(&placed) || attempts >= MAX_ATTEMPTS {
            // Component numbers are not needed by the rules (the generator keeps them for a
            // trophy); `Map::compute_components` computes them on demand.
            break (map, cells);
        }
    };
    map.theme = rng.int(0, 4);
    match request.context {
        FightContext::Test => map.theme = -1,
        FightContext::Tournament => map.theme = 5,
        _ => {}
    }
    debug_assert_eq!(map.grid().len(), grid.len());
    GeneratedMap {
        map,
        cells,
        obstacle_count,
        attempts,
    }
}

/// Builds a fixed map and places the entities on their own cells (setup spec, fixed maps):
/// the obstacle count and the theme are still drawn so later draws stay aligned.
pub fn generate_fixed(
    rng: &mut FightRng,
    request: &MapRequest<'_>,
    fixed: &FixedMap,
) -> GeneratedMap {
    let obstacle_count = rng.int(30, 80);
    let mut map = Map::new();
    map.id = fixed.id;
    for &(cell, id) in &fixed.obstacles {
        map.place_fixed_obstacle(cell, id);
    }
    let two_sides = request.teams.len() == 2;
    let mut cells = Vec::new();
    for (team, entities) in request.teams.iter().enumerate() {
        for placement in entities {
            if placement.dead {
                cells.push((placement.entity, None));
                continue;
            }
            let part = if team == 0 { 1 } else { 4 };
            let mut cell = match placement.cell {
                Some(c) if fixed.id != 0 => Some(c),
                _ if two_sides => random_cell_in_part(rng, &map, part),
                _ => random_cell(rng, &map),
            };
            if two_sides && !cell.is_some_and(|c| map.is_available(c)) {
                cell = random_cell_in_part(rng, &map, part);
            }
            if !cell.is_some_and(|c| map.is_available(c)) {
                cell = random_cell(rng, &map);
            }
            let cell = cell.filter(|&c| map.is_available(c));
            if let Some(c) = cell {
                map.place(placement.entity, c);
            }
            cells.push((placement.entity, cell));
        }
    }
    rng.int(0, 4);
    map.theme = match request.context {
        FightContext::Test => -1,
        FightContext::Tournament => 5,
        _ => fixed.theme,
    };
    GeneratedMap {
        map,
        cells,
        obstacle_count,
        attempts: 1,
    }
}

fn put_obstacles(rng: &mut FightRng, map: &mut Map, count: i32) {
    let grid = map.grid();
    let cell_count = grid.len() as i32;
    for _ in 0..count {
        // The upper bound is inclusive: drawing `cell_count` gives no cell.
        let Some(cell) = grid.cell(rng.int(0, cell_count)) else {
            continue;
        };
        if !map.is_available(cell) {
            continue;
        }
        let mut size = rng.int(1, 2) as i8;
        let kind = rng.int(0, 2) as i16;
        if size == 2 {
            let east = grid.neighbour(cell, Direction::East);
            let south = grid.neighbour(cell, Direction::South);
            let south_east = south.and_then(|s| grid.neighbour(s, Direction::East));
            match (east, south, south_east) {
                (Some(e), Some(s), Some(se))
                    if map.is_available(e) && map.is_available(s) && map.is_available(se) =>
                {
                    for (part, code) in [(e, -1), (s, -2), (se, -3)] {
                        map.set_obstacle(
                            part,
                            Obstacle {
                                kind: 0,
                                size: code,
                            },
                        );
                    }
                }
                _ => size = 1,
            }
        }
        map.set_obstacle(cell, Obstacle { kind, size });
    }
}

fn place_entities(
    rng: &mut FightRng,
    map: &mut Map,
    request: &MapRequest<'_>,
) -> Vec<(EntityId, Option<CellId>)> {
    let grid = map.grid();
    let mut cells: Vec<(EntityId, Option<CellId>, usize)> = Vec::new();
    // Capture the flag: the flags first, on their fixed cells, their zones cleared.
    for (team, entities) in request.teams.iter().enumerate().take(2) {
        for flag in entities.iter().filter(|p| p.kind == crate::flag::FLAG) {
            let home = crate::flag::HOMES[team];
            for around in square(grid, home, crate::flag::ZONE_RADIUS as i32) {
                map.remove_obstacle(around);
            }
            map.place(flag.entity, home);
            cells.push((flag.entity, Some(home), team));
        }
    }
    for (team, entities) in request.teams.iter().enumerate() {
        for placement in entities.iter().filter(|p| p.kind != crate::flag::FLAG) {
            let cell = match request.fight_type {
                FightType::BattleRoyale => random_cell(rng, map),
                FightType::ChestHunt if placement.kind == EntityType::Chest => {
                    random_cell_by_center(rng, map, |d| d <= 3)
                }
                FightType::ChestHunt => random_cell_by_center(rng, map, |d| d >= 12),
                _ if placement.kind == EntityType::Chest => {
                    let has_cell =
                        |t: usize| cells.iter().any(|&(_, c, team)| team == t && c.is_some());
                    if has_cell(0) && has_cell(1) {
                        equal_distance_cell(rng, map, &cells)
                    } else {
                        random_cell(rng, map)
                    }
                }
                _ => random_cell_in_part(rng, map, if team == 0 { 1 } else { 4 }),
            };
            let Some(cell) = cell else {
                cells.push((placement.entity, None, team));
                continue;
            };
            map.place(placement.entity, cell);
            cells.push((placement.entity, Some(cell), team));
            if placement.kind == EntityType::Turret {
                for around in square(grid, cell, 5) {
                    map.remove_obstacle(around);
                }
            }
        }
    }
    cells.into_iter().map(|(e, c, _)| (e, c)).collect()
}

/// Cells of the square of radius `radius` around `cell` (square-grid coordinates).
fn square(grid: &Grid, cell: CellId, radius: i32) -> Vec<CellId> {
    let mut out = Vec::new();
    for dx in -radius..=radius {
        for dy in -radius..=radius {
            if let Some(c) = grid.offset(cell, dx, dy) {
                out.push(c);
            }
        }
    }
    out
}

/// A random free cell; after 65 failed draws, the last drawn cell (possibly occupied).
fn random_cell(rng: &mut FightRng, map: &Map) -> Option<CellId> {
    let grid = map.grid();
    let mut found: Option<CellId> = None;
    let mut retries = 0;
    while !found.is_some_and(|c| map.is_available(c)) {
        found = grid.cell(rng.int(0, grid.len() as i32));
        let give_up = retries > MAX_CELL_RETRIES;
        retries += 1;
        if give_up {
            break;
        }
    }
    found
}

/// A random free cell in one of the four vertical quarters of the map (`part` 1 to 4).
fn random_cell_in_part(rng: &mut FightRng, map: &Map, part: i32) -> Option<CellId> {
    let grid = map.grid();
    let (w, h) = (i32::from(grid.width()), i32::from(grid.height()));
    let mut found: Option<CellId> = None;
    let mut retries = 0;
    while !found.is_some_and(|c| map.is_available(c)) {
        let y = rng.int(0, h - 1);
        let x = rng.int(0, w / 4);
        found = grid.cell(y * (w * 2 - 1) + (part - 1) * w / 4 + x);
        let give_up = retries > MAX_CELL_RETRIES;
        retries += 1;
        if give_up {
            break;
        }
    }
    found
}

/// A random free cell whose distance to the central cell satisfies `keep`; a random cell if
/// there is none.
fn random_cell_by_center(
    rng: &mut FightRng,
    map: &Map,
    keep: impl Fn(u32) -> bool,
) -> Option<CellId> {
    let grid = map.grid();
    let center = CellId((grid.len() / 2) as u16);
    let possible: Vec<CellId> = grid
        .cells()
        .filter(|&c| map.is_available(c) && keep(grid.distance(c, center)))
        .collect();
    pick(rng, map, &possible)
}

/// A random free cell about as far from team 0 as from team 1 (closest member, difference
/// below 2); a random cell if there is none.
fn equal_distance_cell(
    rng: &mut FightRng,
    map: &Map,
    placed: &[(EntityId, Option<CellId>, usize)],
) -> Option<CellId> {
    let grid = map.grid();
    let team_distance = |team: usize, cell: CellId| {
        placed
            .iter()
            .filter(|&&(_, _, t)| t == team)
            .filter_map(|&(_, c, _)| c)
            .map(|c| grid.distance(c, cell))
            .min()
            .unwrap_or(u32::MAX)
    };
    let possible: Vec<CellId> = grid
        .cells()
        .filter(|&c| map.is_available(c) && team_distance(0, c).abs_diff(team_distance(1, c)) < 2)
        .collect();
    pick(rng, map, &possible)
}

fn pick(rng: &mut FightRng, map: &Map, possible: &[CellId]) -> Option<CellId> {
    if possible.is_empty() {
        return random_cell(rng, map);
    }
    let i = rng.int(0, possible.len() as i32 - 1);
    Some(possible[i as usize])
}
