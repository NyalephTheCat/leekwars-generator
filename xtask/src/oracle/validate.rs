//! The validation set: fights between trivial AIs (empty, shooter, chip caster, chatty with a
//! run-time error, infinite loop, compilation error) for each basic fight type, with stats, weapons and
//! seeds drawn from a fixed pseudo-random sequence.

use serde_json::{Value, json};

/// An AI that does nothing.
const EMPTY: &str = "";

/// Moves toward the nearest enemy and shoots until it cannot.
const SHOOTER: &str = r#"var enemy = getNearestEnemy();
if (getWeapon() == null) {
	var weapons = getWeapons();
	if (count(weapons) > 0) setWeapon(weapons[0]);
}
moveToward(enemy);
while (useWeapon(enemy) > 0) {}
"#;

/// Talks, logs, marks cells, shoots; fails at run time on turn 3.
const CHATTY: &str = r#"say("turn " + getTurn());
debug("life " + getLife() + " cell " + getCell());
debugW("warning " + getTurn());
debugE("error " + getTurn());
mark(getCell(), COLOR_RED);
var enemy = getNearestEnemy();
if (getWeapon() == null && count(getWeapons()) > 0) setWeapon(getWeapons()[0]);
moveToward(enemy, 2);
if (getTurn() == 3) {
	var f = null;
	f();
}
useWeapon(enemy);
"#;

/// Acts, then loops forever: hits the operation limit every turn.
const LOOPER: &str = r#"var enemy = getNearestEnemy();
if (getWeapon() == null && count(getWeapons()) > 0) setWeapon(getWeapons()[0]);
moveToward(enemy);
useWeapon(enemy);
var i = 0;
while (true) { i++; }
"#;

/// Casts each of its chips on the enemy, else on itself, then shoots.
const CHIPPER: &str = r#"var enemy = getNearestEnemy();
var me = getEntity();
if (getWeapon() == null && count(getWeapons()) > 0) setWeapon(getWeapons()[0]);
moveToward(enemy, 3);
for (var chip in getChips()) {
	if (useChip(chip, enemy) <= 0) useChip(chip, me);
}
while (useWeapon(enemy) > 0) {}
"#;

/// Does not compile.
const BROKEN: &str = "var x = ;\nmoveToward(getNearestEnemy());\n";

/// Named AIs; the first is the one every fight has at least once.
pub const AIS: [(&str, &str); 6] = [
    ("shooter", SHOOTER),
    ("chipper", CHIPPER),
    ("empty", EMPTY),
    ("chatty", CHATTY),
    ("looper", LOOPER),
    ("broken", BROKEN),
];

/// Weapons (item ids): pistol, machine gun, broadsword, b-laser, neutrino, axe, shotgun, and
/// three whose upstream data differs from the site's (j-laser, desert and glowing sabers).
const WEAPONS: [i64; 10] = [37, 38, 108, 60, 182, 109, 41, 115, 429, 609];

/// Chips: damage, heals, shields, buffs, poison, a bulb, and two whose upstream data differs
/// from the site's (trebuchet, maturation).
const CHIPS: [i64; 20] = [
    1, 3, 19, 8, 2, 21, 15, 6, 5, 97, 20, 4, 10, 32, 67, 92, 94, 73, 414, 442,
];

/// A small deterministic generator (SplitMix64).
pub(super) struct Rng(pub(super) u64);

impl Rng {
    pub(super) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Uniform in `lo..=hi`.
    pub(super) fn range(&mut self, lo: i64, hi: i64) -> i64 {
        let span = u64::try_from(hi - lo + 1).unwrap_or(1);
        lo + i64::try_from(self.next() % span).unwrap_or(0)
    }
}

fn leek(rng: &mut Rng, id: i64, farmer: i64, ai: usize) -> Value {
    let mut weapons: Vec<i64> = Vec::new();
    for _ in 0..rng.range(1, 2) {
        let w = WEAPONS[usize::try_from(rng.range(0, WEAPONS.len() as i64 - 1)).unwrap_or(0)];
        if !weapons.contains(&w) {
            weapons.push(w);
        }
    }
    let mut chips: Vec<i64> = Vec::new();
    for _ in 0..rng.range(0, 6) {
        let c = CHIPS[usize::try_from(rng.range(0, CHIPS.len() as i64 - 1)).unwrap_or(0)];
        if !chips.contains(&c) {
            chips.push(c);
        }
    }
    let (name, code) = AIS[ai];
    json!({
        "id": id, "name": format!("L{id}-{name}"), "farmer": farmer,
        "level": rng.range(50, 301), "life": rng.range(300, 3000),
        "strength": rng.range(0, 400), "agility": rng.range(0, 300),
        "wisdom": rng.range(0, 200), "resistance": rng.range(0, 200),
        "science": rng.range(0, 200), "magic": rng.range(0, 200),
        "frequency": rng.range(100, 300), "tp": rng.range(8, 16), "mp": rng.range(3, 6),
        "cores": rng.range(2, 10), "ram": rng.range(6, 20),
        "weapons": weapons, "chips": chips,
        "ai": { "files": { format!("{name}.leek"): code }, "version": 4, "strict": false },
    })
}

/// `per_type` scenarios for each of solo, farmer, team and battle royale.
pub fn scenarios(per_type: usize) -> Vec<Value> {
    let mut rng = Rng(0x6c65_656b);
    let mut out = Vec::new();
    for (type_name, context) in [
        ("solo", "garden"),
        ("farmer", "garden"),
        ("team", "garden"),
        ("battle_royale", "battle_royale"),
    ] {
        for n in 0..per_type {
            let team_count = if type_name == "battle_royale" {
                rng.range(3, 8)
            } else {
                2
            };
            let per_team = match type_name {
                "farmer" | "team" => rng.range(2, 4),
                _ => 1,
            };
            let mut next_id = 1;
            let mut teams = Vec::new();
            for t in 0..team_count {
                let mut entities = Vec::new();
                for _ in 0..per_team {
                    // Each fight has a shooter on its first team; the others draw an AI
                    let ai = if t == 0 && entities.is_empty() {
                        0
                    } else {
                        usize::try_from(rng.range(0, AIS.len() as i64 - 1)).unwrap_or(0)
                    };
                    let farmer = match type_name {
                        "farmer" => t + 1,
                        _ => next_id,
                    };
                    entities.push(leek(&mut rng, next_id, farmer, ai));
                    next_id += 1;
                }
                let mut team = json!({ "entities": entities });
                if type_name == "team" {
                    team["id"] = json!(t + 1);
                    team["name"] = json!(format!("Team {}", t + 1));
                }
                teams.push(team);
            }
            out.push(json!({
                "id": format!("{type_name}-{n}"),
                "type": type_name, "context": context,
                "seed": rng.range(1, i64::from(i32::MAX)),
                "teams": teams,
            }));
        }
    }
    out
}
