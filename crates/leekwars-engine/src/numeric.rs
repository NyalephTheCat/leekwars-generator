//! Java numeric semantics the rules depend on.

/// Java `Math.round(double)` narrowed to `int`: nearest integer, exact halves toward +∞
/// (`2.5 → 3`, `−2.5 → −2`), `NaN → 0`, saturating.
pub fn jround(x: f64) -> i32 {
    if x.is_nan() {
        return 0;
    }
    let f = x.floor();
    let r = if x - f >= 0.5 { f + 1.0 } else { f };
    // Java: Math.round gives a long (saturating), then (int) keeps the low 32 bits. Values here
    // stay far inside the int range; saturate to the long range then wrap like Java would.
    let long = if r >= 9.223_372_036_854_776e18 {
        i64::MAX
    } else if r <= -9.223_372_036_854_776e18 {
        i64::MIN
    } else {
        r as i64
    };
    long as i32
}

/// Java `(int)` cast of a `double`: truncation toward zero, `NaN → 0`, saturating at the `int`
/// range (Rust's `as` has exactly these semantics).
pub fn jtrunc(x: f64) -> i32 {
    x as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_like_java() {
        assert_eq!(jround(2.5), 3);
        assert_eq!(jround(-2.5), -2);
        assert_eq!(jround(-2.6), -3);
        assert_eq!(jround(0.499_999_999_999_999_94), 0);
        assert_eq!(jround(f64::NAN), 0);
        assert_eq!(
            jround(1e300),
            -1,
            "long saturation then int narrowing keeps the low bits"
        );
    }

    #[test]
    fn trunc_like_java() {
        assert_eq!(jtrunc(-2.9), -2);
        assert_eq!(jtrunc(2.9), 2);
        assert_eq!(jtrunc(f64::NAN), 0);
        assert_eq!(jtrunc(1e20), i32::MAX);
    }
}
