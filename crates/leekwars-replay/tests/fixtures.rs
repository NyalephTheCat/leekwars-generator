//! Setup replay on the public fixtures: one anonymised real fight per fight type, copied from
//! leekwars-core (`cargo xtask fixtures` there).

use leekwars_fightlog::FightRecord;
use leekwars_replay::{Divergence, check_setup};

const FIXTURES: &[(&str, &str)] = &[
    ("solo", include_str!("fixtures/solo.json")),
    ("farmer", include_str!("fixtures/farmer.json")),
    ("team", include_str!("fixtures/team.json")),
    ("battle-royale", include_str!("fixtures/battle-royale.json")),
    ("boss", include_str!("fixtures/boss.json")),
    ("war", include_str!("fixtures/war.json")),
    ("chest-hunt", include_str!("fixtures/chest-hunt.json")),
    ("colossus", include_str!("fixtures/colossus.json")),
];

#[test]
fn setup_of_every_fight_type() {
    for (name, json) in FIXTURES {
        let record = FightRecord::from_json(json.as_bytes()).unwrap();
        match check_setup(&record) {
            Ok(report) => assert!(report.attempts >= 1, "{name}"),
            // Boss fights use fixed maps, not supported yet.
            Err(Divergence::Unsupported(_)) if *name == "boss" => {}
            Err(e) => panic!("{name}: {e}"),
        }
    }
}
