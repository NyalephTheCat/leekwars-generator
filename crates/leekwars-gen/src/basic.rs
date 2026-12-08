//! The "basic" native AI of the throughput benchmark (same behaviour as the prototype's and the
//! C port's benchmark AI, so the work per fight is comparable).

use leekwars_engine::fight::Fight;
use leekwars_engine::geometry;
use leekwars_engine::map::EntityId;
use leekwars_engine::turn::Controller;

/// Magnum: the weapon the AI equips.
pub const PRIMARY_WEAPON: i32 = 45;
/// Damage chips, tried in this order after the weapon.
pub const DAMAGE_CHIPS: [i32; 2] = [5, 18];
/// Self-heal below half life.
pub const CURE: i32 = 4;
/// Self-shield whenever it is off cooldown.
pub const HELMET: i32 = 21;

/// Attack the nearest enemy; move toward it once per turn when nothing else works.
#[derive(Clone, Copy, Debug, Default)]
pub struct BasicAi;

fn nearest_enemy(fight: &Fight<'_>, me: EntityId) -> Option<EntityId> {
    let grid = fight.map.grid();
    let my_cell = fight.entity(me).cell?;
    let mine = grid.geometry(my_cell);
    let team = fight.entity(me).team;
    fight
        .entities
        .iter()
        .filter(|e| e.team != team && e.is_alive())
        .filter_map(|e| {
            let g = grid.geometry(e.cell?);
            let (dx, dy) = (i32::from(g.x - mine.x), i32::from(g.y - mine.y));
            Some((dx * dx + dy * dy, e.id))
        })
        .min()
        .map(|(_, id)| id)
}

impl Controller for BasicAi {
    fn play_turn(&mut self, fight: &mut Fight<'_>, me: EntityId) {
        let Some(enemy) = nearest_enemy(fight, me) else {
            return;
        };
        if fight.entity(me).weapon != Some(PRIMARY_WEAPON) {
            fight.set_weapon(me, PRIMARY_WEAPON);
        }
        let Some(own) = fight.entity(me).cell else {
            return;
        };
        if 2 * fight.entity(me).life < fight.entity(me).max_life {
            fight.use_chip(me, CURE, own, self);
        }
        fight.use_chip(me, HELMET, own, self);
        let mut moved = false;
        while fight.entity(me).is_alive() && fight.entity(enemy).is_alive() {
            let Some(target) = fight.entity(enemy).cell else {
                break;
            };
            if fight.use_weapon(me, target, self) > 0 {
                continue;
            }
            if DAMAGE_CHIPS
                .iter()
                .any(|&chip| fight.use_chip(me, chip, target, self) > 0)
            {
                continue;
            }
            let mp = fight.entity(me).mp();
            if moved || mp <= 0 {
                break;
            }
            moved = true;
            let Some(from) = fight.entity(me).cell else {
                break;
            };
            if let Some(path) = geometry::astar_path(&fight.map, from, &[target], &[]) {
                let steps = path.len().min(mp as usize);
                if steps > 0 {
                    fight.move_entity(me, &path[..steps], self);
                }
            }
        }
    }
}
