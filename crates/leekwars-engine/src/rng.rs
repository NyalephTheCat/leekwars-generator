//! The fight's random generator.
//!
//! One generator per fight, shared by map generation, start order, critical hits, damage rolls
//! and the other random rules. It is a 64-bit linear congruential generator returning 16 bits
//! per draw; arithmetic follows Java `long` semantics (wrapping multiplication, division and
//! remainder truncating toward zero), so the same seed gives the same draws as the official
//! generator. Every draw's position matters: an extra or missing draw shifts all later ones.

/// The fight's random generator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FightRng {
    state: i64,
    draws: u64,
}

impl FightRng {
    /// A generator seeded like the official one (the seed is a 32-bit integer).
    pub fn new(seed: i32) -> Self {
        FightRng {
            state: i64::from(seed),
            draws: 0,
        }
    }

    /// Number of values drawn so far (for diagnostics).
    pub fn draws(&self) -> u64 {
        self.draws
    }

    /// A value in `(0, 1)`: one of 65,535 multiples of 1/65,536 (never 0 or 1 for
    /// non-negative states).
    pub fn next_f64(&mut self) -> f64 {
        self.draws += 1;
        self.state = self.state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        // Java `long` division and remainder truncate toward zero, like Rust's.
        let r = (self.state / 65_536) % 32_768 + 32_768;
        r as f64 / 65_536.0
    }

    /// An integer in `[min, max]` (inclusive), or `0` without drawing if the range is empty.
    pub fn int(&mut self, min: i32, max: i32) -> i32 {
        let span = i64::from(max) - i64::from(min) + 1;
        if span <= 0 {
            return 0;
        }
        // `(int)` of a non-negative double: truncation.
        min + (self.next_f64() * span as f64) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_in_range() {
        let mut a = FightRng::new(253_043_708);
        let mut b = a;
        for _ in 0..10_000 {
            let x = a.next_f64();
            assert!(x > 0.0 && x < 1.0);
            assert_eq!(x, b.next_f64());
        }
        assert_eq!(a.draws(), 10_000);
        let mut r = FightRng::new(-5);
        for _ in 0..10_000 {
            let v = r.int(30, 80);
            assert!((30..=80).contains(&v));
        }
        let before = r.draws();
        assert_eq!(r.int(5, 4), 0);
        assert_eq!(r.draws(), before, "empty range draws nothing");
    }

    #[test]
    fn reference_vectors() {
        // Computed independently with Java `long` semantics (wrapping, truncating division).
        let mut r = FightRng::new(0);
        assert_eq!(r.next_f64(), 0.5);
        assert_eq!(r.next_f64(), 0.827_575_683_593_75);
        assert_eq!(r.next_f64(), 0.152_420_043_945_312_5);
        // Negative states exercise truncation toward zero.
        let mut r = FightRng::new(-5);
        assert_eq!(r.next_f64(), 0.215_347_290_039_062_5);
        assert_eq!(r.next_f64(), 0.026_123_046_875);
    }
}
