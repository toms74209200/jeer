use crate::parser::literals::Floating;

struct Decimal {
    digits: String,
    exponent: i32,
}

fn selected<T>(value: T) -> Decimal
where
    T: std::fmt::LowerExp + std::str::FromStr + PartialEq,
{
    let shortest = format!("{value:e}");
    let length = shortest
        .bytes()
        .take_while(|&byte| byte != b'e')
        .filter(u8::is_ascii_digit)
        .count();
    let closest = format!("{value:.*e}", length.max(2) - 1);
    let chosen = match closest.parse::<T>() {
        Ok(rounded) if rounded == value => closest,
        _ => shortest,
    };
    let digits: String = chosen
        .bytes()
        .take_while(|&byte| byte != b'e')
        .filter(u8::is_ascii_digit)
        .map(char::from)
        .collect();
    let (sign, magnitude) = chosen
        .bytes()
        .skip_while(|&byte| byte != b'e')
        .skip(1)
        .fold((1, 0), |(sign, magnitude), byte| match byte {
            b'-' => (-1, magnitude),
            digit => (sign, magnitude * 10 + i32::from(digit - b'0')),
        });
    Decimal {
        digits: format!("{:0<1}", digits.trim_end_matches('0')),
        exponent: sign * magnitude,
    }
}

pub(super) fn printed(floating: Floating) -> String {
    let (Decimal { digits, exponent }, suffix) = match floating {
        Floating::Float(value) => (selected(value), "F"),
        Floating::Double(value) => (selected(value), ""),
    };
    let decimal = match exponent {
        0..=6 => {
            let integral = exponent.unsigned_abs() as usize + 1;
            let padded = format!("{digits:0<integral$}");
            let (integer, fraction) = padded.split_at(integral);
            format!("{integer}.{fraction:0<1}")
        }
        -3..=-1 => format!(
            "0.{digits:0>width$}",
            width = digits.len() + exponent.unsigned_abs() as usize - 1
        ),
        _ => {
            let (head, tail) = digits.split_at(1);
            format!("{head}.{tail:0<1}E{exponent}")
        }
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
