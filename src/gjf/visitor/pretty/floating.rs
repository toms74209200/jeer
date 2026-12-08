use crate::parser::literals::Floating;

fn selected<T>(value: T) -> String
where
    T: std::fmt::LowerExp + std::str::FromStr + PartialEq,
{
    let shortest = format!("{value:e}");
    let length = shortest
        .split('e')
        .next()
        .unwrap_or_default()
        .bytes()
        .filter(u8::is_ascii_digit)
        .count();
    let closest = format!("{value:.*e}", length.max(2) - 1);
    match closest.parse::<T>() {
        Ok(rounded) if rounded == value => closest,
        _ => shortest,
    }
}

pub(super) fn printed(floating: Floating) -> String {
    let (selected, suffix) = match floating {
        Floating::Float(value) => (selected(value), "F"),
        Floating::Double(value) => (selected(value), ""),
    };
    let (mantissa, exponent) = selected.split_once('e').unwrap_or_default();
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let (head, tail) = digits.split_at(1);
    let tail = tail.trim_end_matches('0');
    let decimal = match exponent.parse::<i32>() {
        Ok(whole @ 0..=6) => {
            let padded = format!(
                "{head}{tail:0<whole$}",
                whole = whole.unsigned_abs() as usize
            );
            let (integer, fraction) = padded.split_at(whole.unsigned_abs() as usize + 1);
            format!("{integer}.{fraction:0<1}")
        }
        Ok(leading @ -3..=-1) => format!(
            "0.{head:0>leading$}{tail}",
            leading = leading.unsigned_abs() as usize
        ),
        _ => format!("{head}.{tail:0<1}E{exponent}"),
    };
    format!("{decimal}{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_printed_with_each_floating_value_then_returns_java_s_to_string() {
        let cases = [
            (Floating::Double(1.0), "1.0"),
            (Floating::Double(10.25), "10.25"),
            (Floating::Double(1e6), "1000000.0"),
            (Floating::Double(9_999_999.0), "9999999.0"),
            (Floating::Double(1e7), "1.0E7"),
            (Floating::Double(0.001), "0.001"),
            (Floating::Double(0.1), "0.1"),
            (Floating::Double(0.000_999), "9.99E-4"),
            (Floating::Double(0.0), "0.0"),
            (Floating::Double(1.5e-4), "1.5E-4"),
            (Floating::Double(f64::from_bits(1)), "4.9E-324"),
            (Floating::Double(f64::from_bits(2)), "9.9E-324"),
            (Floating::Double(f64::MAX), "1.7976931348623157E308"),
            (
                Floating::Double(0.300_000_000_000_000_04),
                "0.30000000000000004",
            ),
            (
                Floating::Double(f64::from_bits(6 << 52)),
                "7.120236347223045E-307",
            ),
            (Floating::Float(1.0), "1.0F"),
            (Floating::Float(f32::from_bits(1)), "1.4E-45F"),
            (Floating::Float(2.0_f32.powi(-12)), "2.4414062E-4F"),
            (Floating::Float(2.0_f32.powi(-96)), "1.2621775E-29F"),
            (Floating::Float(16_777_216.0), "1.6777216E7F"),
        ];
        for (floating, expected) in cases {
            let printed = printed(floating);

            assert_eq!(printed, expected, "{floating:?}");
        }
    }
}
