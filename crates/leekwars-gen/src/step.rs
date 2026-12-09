//! Costs of the step API on the benchmark fights: snapshots, legal actions, apply.

use std::hint::black_box;
use std::time::{Duration, Instant};

use leekwars_engine::fight::Fight;
use leekwars_engine::setup::FightSpec;
use leekwars_engine::step::{Action, Legal};
use leekwars_engine::turn::{Controller, Passive};

use crate::basic::BasicAi;

/// Accumulated time and count of one operation.
#[derive(Default)]
struct Meter {
    total: Duration,
    count: u64,
}

impl Meter {
    fn time<R>(&mut self, f: impl FnOnce() -> R) -> R {
        let t = Instant::now();
        let r = black_box(f());
        self.total += t.elapsed();
        self.count += 1;
        r
    }

    fn ns(&self) -> f64 {
        self.total.as_secs_f64() * 1e9 / self.count.max(1) as f64
    }
}

/// Plays `fights` benchmark fights with the basic AI driven by the step API and, at every
/// turn start, measures a snapshot, a copy into a reused state, the legal actions (all and
/// pruned) and applying each pruned action to a copy.
pub fn run(spec: &FightSpec<'_>, fights: u32) {
    let mut snapshot = Meter::default();
    let mut copy = Meter::default();
    let mut legal = Meter::default();
    let mut pruned = Meter::default();
    let mut apply = Meter::default();
    let (mut n_legal, mut n_pruned) = (0usize, 0usize);
    let mut scratch = Fight::new(spec.catalog, 0, spec.fight_type, spec.context);
    let mut actions = Vec::new();
    let mut ai = BasicAi;
    for seed in 1..=fights as i32 {
        let mut fight = Fight::setup_seeded(spec, seed);
        fight.log_enabled = false;
        fight.start();
        while let Some(me) = fight.advance(&mut Passive, &mut |_, _| true) {
            drop(snapshot.time(|| fight.snapshot()));
            copy.time(|| scratch.copy_from(&fight));
            actions.clear();
            legal.time(|| fight.legal_actions(me, &mut actions));
            n_legal += actions.len();
            actions.clear();
            pruned.time(|| fight.legal_actions_with(me, Legal::PRUNED, &mut actions));
            n_pruned += actions.len();
            for a in actions.iter().filter(|a| **a != Action::EndTurn) {
                scratch.copy_from(&fight);
                apply.time(|| scratch.apply(me, a, &mut Passive));
            }
            ai.play_turn(&mut fight, me);
            fight.apply(me, &Action::EndTurn, &mut ai);
        }
    }
    let turns = snapshot.count.max(1) as f64;
    println!(
        "{fights} fights, {} turns: snapshot {:.0} ns, copy_from (reused) {:.0} ns, \
         legal_actions {:.0} ns ({:.1} actions), pruned {:.0} ns ({:.1} actions), apply {:.0} ns",
        snapshot.count,
        snapshot.ns(),
        copy.ns(),
        legal.ns(),
        n_legal as f64 / turns,
        pruned.ns(),
        n_pruned as f64 / turns,
        apply.ns(),
    );
}
