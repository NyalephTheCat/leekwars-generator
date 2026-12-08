//! Fight characteristics: the generator's 18-slot stat vector.

use std::ops::{Index, IndexMut};

/// A fight characteristic, with the generator's slot numbers (7 and 8 are unused).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(usize)]
pub enum FightStat {
    /// Life (only the starting life: current life is separate).
    Life = 0,
    /// Turn points.
    Tp = 1,
    /// Movement points.
    Mp = 2,
    /// Strength.
    Strength = 3,
    /// Agility.
    Agility = 4,
    /// Frequency.
    Frequency = 5,
    /// Wisdom.
    Wisdom = 6,
    /// Absolute shield.
    AbsoluteShield = 9,
    /// Relative shield (percent).
    RelativeShield = 10,
    /// Resistance.
    Resistance = 11,
    /// Science.
    Science = 12,
    /// Magic.
    Magic = 13,
    /// Damage return (percent).
    DamageReturn = 14,
    /// Power (percent bonus to damage and poison).
    Power = 15,
    /// Cores.
    Cores = 16,
    /// RAM.
    Ram = 17,
}

impl FightStat {
    /// Every characteristic, in slot order.
    pub const ALL: [FightStat; 16] = [
        FightStat::Life,
        FightStat::Tp,
        FightStat::Mp,
        FightStat::Strength,
        FightStat::Agility,
        FightStat::Frequency,
        FightStat::Wisdom,
        FightStat::AbsoluteShield,
        FightStat::RelativeShield,
        FightStat::Resistance,
        FightStat::Science,
        FightStat::Magic,
        FightStat::DamageReturn,
        FightStat::Power,
        FightStat::Cores,
        FightStat::Ram,
    ];

    /// The fight characteristic of a game characteristic.
    pub fn from_data(stat: leekwars_data::Stat) -> FightStat {
        use leekwars_data::Stat as S;
        match stat {
            S::Life => FightStat::Life,
            S::Strength => FightStat::Strength,
            S::Wisdom => FightStat::Wisdom,
            S::Agility => FightStat::Agility,
            S::Resistance => FightStat::Resistance,
            S::Science => FightStat::Science,
            S::Magic => FightStat::Magic,
            S::Frequency => FightStat::Frequency,
            S::Cores => FightStat::Cores,
            S::Ram => FightStat::Ram,
            S::Tp => FightStat::Tp,
            S::Mp => FightStat::Mp,
        }
    }
}

/// One value per slot.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct StatVec(pub [i32; 18]);

impl StatVec {
    /// All zero.
    pub const ZERO: StatVec = StatVec([0; 18]);

    /// Non-zero slots in ascending slot order (the generator's iteration order).
    pub fn non_zero(&self) -> impl Iterator<Item = (usize, i32)> + '_ {
        self.0.iter().copied().enumerate().filter(|&(_, v)| v != 0)
    }

    /// Adds another vector slot by slot (wrapping, like Java `int`).
    pub fn add(&mut self, other: &StatVec) {
        for (a, b) in self.0.iter_mut().zip(other.0) {
            *a = a.wrapping_add(b);
        }
    }
}

impl Index<FightStat> for StatVec {
    type Output = i32;
    fn index(&self, stat: FightStat) -> &i32 {
        &self.0[stat as usize]
    }
}

impl IndexMut<FightStat> for StatVec {
    fn index_mut(&mut self, stat: FightStat) -> &mut i32 {
        &mut self.0[stat as usize]
    }
}
