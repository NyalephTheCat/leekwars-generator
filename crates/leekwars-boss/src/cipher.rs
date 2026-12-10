//! The Evil Pumpkin's cipher (`docs/rules/bosses.md` §4): the pumpkin-side mobs speak numbers
//! (100–999) in Glagolitic numerals; every block of three numbers, concatenated in some order,
//! is `N = C × p × q` with `p`, `q` primes above 612, and `C` (a cell) is where the next check
//! awakens a dead mob, unless it is taken.

use leekwars_engine::rng::FightRng;

/// Units 1–9.
const UNITS: [u32; 9] = [
    0x2C00, 0x2C01, 0x2C02, 0x2C03, 0x2C04, 0x2C05, 0x2C06, 0x2C07, 0x2C08,
];
/// Tens 10–90 (U+2C0A is skipped).
const TENS: [u32; 9] = [
    0x2C09, 0x2C0B, 0x2C0C, 0x2C0D, 0x2C0E, 0x2C0F, 0x2C10, 0x2C11, 0x2C12,
];
/// Hundreds 100–900 (U+2C1A is skipped).
const HUNDREDS: [u32; 9] = [
    0x2C13, 0x2C14, 0x2C15, 0x2C16, 0x2C17, 0x2C18, 0x2C19, 0x2C1B, 0x2C1C,
];

/// What a mob says when the checked cell is free (it awakens a dead ally there).
pub const PRIVET: &str = "ⱂⱃⰻⰲⰵⱅ ⰱⱃⰰⱅ!";
/// What a mob says when the checked cell is taken (it exasperates).
pub const KOPILE: &str = "ⰽⱁⱂⰻⰾⰵ!!";

/// A number (1–999) in Glagolitic numerals: hundreds, tens, units, a zero digit left out.
pub fn encode(n: u32) -> String {
    let mut s = String::new();
    for (digit, table) in [
        (n / 100 % 10, &HUNDREDS),
        (n / 10 % 10, &TENS),
        (n % 10, &UNITS),
    ] {
        if digit > 0 {
            s.push(char::from_u32(table[digit as usize - 1]).unwrap_or('?'));
        }
    }
    s
}

/// The number a message spells, if it is one.
pub fn decode(s: &str) -> Option<u32> {
    let mut v = 0;
    for ch in s.chars() {
        let c = u32::from(ch);
        let d = |t: &[u32; 9]| t.iter().position(|&x| x == c).map(|i| i as u32 + 1);
        if let Some(u) = d(&UNITS) {
            v += u;
        } else if let Some(t) = d(&TENS) {
            v += 10 * t;
        } else {
            let h = d(&HUNDREDS)?;
            v += 100 * h;
        }
    }
    (v > 0).then_some(v)
}

fn smallest_factor(n: u64) -> u64 {
    if n.is_multiple_of(2) {
        return 2;
    }
    let mut d = 3;
    while d * d <= n {
        if n.is_multiple_of(d) {
            return d;
        }
        d += 2;
    }
    n
}

fn is_prime(n: u64) -> bool {
    n >= 2 && smallest_factor(n) == n
}

/// The cell a block of three numbers encodes: over the six orders, the largest `C ≤ 612`
/// dividing the concatenation with a cofactor made of two primes above 612; `None` if no order
/// fits.
pub fn decode_cell(parts: [u32; 3]) -> Option<u32> {
    let [a, b, c] = parts.map(u64::from);
    let mut best: Option<u64> = None;
    for [x, y, z] in [
        [a, b, c],
        [a, c, b],
        [b, a, c],
        [b, c, a],
        [c, a, b],
        [c, b, a],
    ] {
        let n = x * 1_000_000 + y * 1_000 + z;
        for d in (1..=612u64).rev() {
            if best.is_some_and(|b| d <= b) {
                break;
            }
            if n % d != 0 {
                continue;
            }
            let k = n / d;
            let p = smallest_factor(k);
            if p > 612 && k / p > 612 && is_prime(k / p) {
                best = Some(d);
            }
            break;
        }
    }
    best.map(|b| b as u32)
}

/// A block's three numbers, in speaking order, for cell `cell` (100–612): `cell × p × q` with
/// two primes above 612, nine digits, each three-digit part at least 100, the parts shuffled.
pub fn make_block(cell: u32, rng: &mut FightRng) -> [u32; 3] {
    let c = u64::from(cell);
    loop {
        let p = loop {
            let p = rng.int(613, 9_000) as u64;
            if is_prime(p) {
                break p;
            }
        };
        let lo = 100_000_000u64.div_ceil(c * p);
        let hi = 999_999_999 / (c * p);
        if hi < lo.max(613) {
            continue;
        }
        let lo = lo.max(613);
        let q = rng.int(lo as i32, hi as i32) as u64;
        if !is_prime(q) {
            continue;
        }
        let n = c * p * q;
        let parts = [n / 1_000_000, n / 1_000 % 1_000, n % 1_000];
        if parts.iter().any(|&x| x < 100) {
            continue;
        }
        if decode_cell(parts.map(|x| x as u32)) != Some(cell) {
            continue;
        }
        let mut out = parts.map(|x| x as u32);
        // Shuffle.
        for i in (1..3).rev() {
            let j = rng.int(0, i as i32) as usize;
            out.swap(i, j);
        }
        return out;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numerals_round_trip() {
        for n in [1, 9, 10, 99, 100, 607, 799, 802, 999] {
            assert_eq!(decode(&encode(n)), Some(n), "{n}");
        }
        assert_eq!(decode("ⰙⰒⰈ"), Some(799));
        assert_eq!(decode("ⰘⰆ"), Some(607));
        assert_eq!(decode(KOPILE), None);
    }

    #[test]
    fn recorded_block_decodes() {
        // Fight 54152732, turns 1–2: 222, 178, 522 → 394.
        assert_eq!(decode_cell([222, 178, 522]), Some(394));
    }

    #[test]
    fn made_blocks_decode() {
        let mut rng = FightRng::new(5);
        for cell in [100, 101, 300, 394, 500, 612] {
            let b = make_block(cell, &mut rng);
            assert_eq!(decode_cell(b), Some(cell), "{cell}: {b:?}");
        }
    }
}
