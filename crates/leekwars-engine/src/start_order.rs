//! Who plays first.
//!
//! Each team is sorted by frequency (highest first, stable). Teams are then drawn one by one:
//! a team's weight is `1 / (1 + 10^((Σf − f) / 100))`, where `f` is its best frequency and `Σf`
//! the sum over teams; one draw per team picks among the remaining teams. Entities then play in
//! turn: the first of each team in team order, then the second of each, and so on.

use crate::map::EntityId;
use crate::rng::FightRng;

/// An entity entering the start order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contender {
    /// The entity.
    pub entity: EntityId,
    /// Its team (0-based, teams numbered without gaps).
    pub team: usize,
    /// Its frequency.
    pub frequency: i32,
}

/// Draws the start order of `contenders` (given in team insertion order).
pub fn compute(rng: &mut FightRng, contenders: &[Contender]) -> Vec<EntityId> {
    let team_count = contenders.iter().map(|c| c.team + 1).max().unwrap_or(0);
    let mut teams: Vec<Vec<Contender>> = vec![Vec::new(); team_count];
    for c in contenders {
        teams[c.team].push(*c);
    }
    for team in &mut teams {
        team.sort_by_key(|c| std::cmp::Reverse(c.frequency));
    }

    let best: Vec<f64> = teams
        .iter()
        .map(|t| t.first().map_or(0.0, |c| f64::from(c.frequency)))
        .collect();
    let sum: f64 = best.iter().sum();
    let mut probas: Vec<f64> = best
        .iter()
        .map(|f| 1.0 / (1.0 + 10f64.powf((sum - f) / 100.0)))
        .collect();
    let mut psum: f64 = probas.iter().sum();
    probas.iter_mut().for_each(|p| *p /= psum);
    psum = 1.0;

    let mut remaining: Vec<usize> = (0..team_count).collect();
    let mut team_order = Vec::with_capacity(team_count);
    for _ in 0..team_count {
        let mut v = rng.next_f64();
        for i in 0..remaining.len() {
            let team = remaining[i];
            let p = probas[team];
            // The last remaining team is the fallback when rounding leaves `v` above the sum.
            if v <= p || i == remaining.len() - 1 {
                team_order.push(team);
                remaining.remove(i);
                psum -= p;
                break;
            }
            v -= p;
        }
        probas.iter_mut().for_each(|p| *p /= psum);
        psum = 1.0;
    }

    let mut order = Vec::with_capacity(contenders.len());
    let mut queues: Vec<std::collections::VecDeque<Contender>> =
        teams.into_iter().map(Into::into).collect();
    let mut i = 0;
    while order.len() < contenders.len() {
        if let Some(c) = queues[team_order[i]].pop_front() {
            order.push(c.entity);
        }
        i = (i + 1) % team_order.len();
    }
    order
}
