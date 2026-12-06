//! Number formatting that mirrors the reference implementation.
//!
//! The Python reference dumps style floats with `{0:g}` (six significant
//! digits, trailing zeros removed, scientific notation for very small or
//! very large values) and rounds resolution-scaled values with `round(x, 1)`.

/// Formats a float the way Python's `{0:g}` does (precision 6).
pub fn fmt_g(value: f64) -> String {
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0".to_string()
        } else {
            "0".to_string()
        };
    }

    // Six significant digits, correctly rounded from the exact value.
    let scientific = format!("{:.5e}", value);
    let (mantissa, exp) = scientific.split_once('e').expect("scientific notation");
    let negative = mantissa.starts_with('-');
    let digits: String = mantissa
        .chars()
        .filter(|c| *c != '-' && *c != '.')
        .collect();
    let mut exponent: i32 = exp.parse().expect("exponent");

    // Strip trailing zeros. The decimal exponent is position-based
    // (value = int(digits) * 10^(exponent - len + 1)), so removing a
    // trailing zero together with its digit leaves the value unchanged.
    let mut digits = digits;
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
    }
    if digits == "0" {
        exponent = 0;
    }

    let sign = if negative { "-" } else { "" };

    // Python's %g uses scientific notation when exp < -4 or exp >= 6.
    if !(-4..6).contains(&exponent) {
        let mut mantissa_out = String::new();
        mantissa_out.push_str(&digits[..1]);
        if digits.len() > 1 {
            mantissa_out.push('.');
            mantissa_out.push_str(&digits[1..]);
        }
        let exp_sign = if exponent < 0 { '-' } else { '+' };
        let exp_abs = exponent.abs();
        format!("{sign}{mantissa_out}e{exp_sign}{exp_abs:02}")
    } else if exponent >= 0 {
        let point = exponent as usize + 1;
        if digits.len() > point {
            format!("{sign}{}.{}", &digits[..point], &digits[point..])
        } else {
            let mut out = String::from(sign);
            out.push_str(&digits);
            out.extend(std::iter::repeat_n('0', point - digits.len()));
            out
        }
    } else {
        let zeros = (-exponent - 1) as usize;
        format!("{sign}0.{}{digits}", "0".repeat(zeros))
    }
}

/// Rounds to one decimal place the way Python's `round(x, 1)` does.
///
/// Both implementations round the exact binary value to one decimal digit
/// with ties-to-even, then convert back to the nearest float.
pub fn round1(value: f64) -> f64 {
    if value.is_finite() {
        format!("{value:.1}").parse().unwrap_or(value)
    } else {
        value
    }
}

/// Truncates toward zero like Python's `int(float)`.
pub fn trunc_i64(value: f64) -> i64 {
    value as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn g_format_matches_python() {
        assert_eq!(fmt_g(75.0), "75");
        assert_eq!(fmt_g(60.0), "60");
        assert_eq!(fmt_g(100.0), "100");
        assert_eq!(fmt_g(103.0), "103");
        assert_eq!(fmt_g(0.0), "0");
        assert_eq!(fmt_g(-0.0), "-0");
        assert_eq!(fmt_g(3.6), "3.6");
        assert_eq!(fmt_g(1.5), "1.5");
        assert_eq!(fmt_g(0.5), "0.5");
        assert_eq!(fmt_g(-3.6), "-3.6");
        assert_eq!(fmt_g(0.000123456), "0.000123456");
        assert_eq!(fmt_g(0.0000123456), "1.23456e-05");
        assert_eq!(fmt_g(1234567.0), "1.23457e+06");
        assert_eq!(fmt_g(123456.0), "123456");
        assert_eq!(fmt_g(0.30000000000000004), "0.3");
        assert_eq!(fmt_g(25.000000000000004), "25");
        assert_eq!(fmt_g(1.1999999999999997), "1.2");
    }

    #[test]
    fn round1_matches_python() {
        assert_eq!(round1(1.5), 1.5);
        assert_eq!(round1(0.5), 0.5);
        assert_eq!(round1(18.333333333333332), 18.3);
        assert_eq!(round1(1.1999999999999997), 1.2);
        assert_eq!(round1(0.6666666666666666), 0.7);
        assert_eq!(round1(0.6666666666666666_f64 * 2.0), 1.3);
        // 2.675 is stored as 2.67499999999999982..., but rounding to one
        // decimal still yields 2.7, exactly like Python's round(2.675, 1).
        assert_eq!(round1(2.675), 2.7);
        // Python's round(2.675, 2) == 2.67 (the classic float example).
        let value = 2.675_f64;
        assert_eq!(format!("{value:.2}"), "2.67");
    }

    #[test]
    fn trunc_matches_python_int() {
        assert_eq!(trunc_i64(24.999999999999996), 24);
        assert_eq!(trunc_i64(25.0), 25);
        assert_eq!(trunc_i64(-1.5), -1);
    }
}
