# Clamp the exponent of a hexadecimal floating-point literal

Bounded context: `parser` (`src/parser/literals.rs`).

The oracle rejects `class A { Object x = 0x.00000000001p-170141183460469231731687303715884105728; }` with "floating-point number too small", while jeer rejects it with "floating-point number too large". The oracle rejects `class A { Object x = 0x3p170141183460469231731687303715884105727; }` with "floating-point number too large", while jeer rejects it with "floating-point number too small".

`floating` parses the exponent as an `i128` and falls back to the bounds of `i64` only when that parse fails, so an exponent near either bound of `i128` goes on as it is. The arithmetic on it then overflows in three places, and a release build wraps around:

- `power - 4 * fraction.chars().count() as i128` in `floating`, when the exponent is less than four times the count of the fraction's digits above the least `i128`. The result becomes a huge positive exponent: "too large" in place of "too small".
- `bits.len() as i128 - 1 + exponent` in `binary`, when the exponent is the greatest `i128` or near it and the significand has more than one bit after its leading zeros. The highest bit becomes a huge negative exponent: "too small" in place of "too large". With a zero significand and the least `i128` the sum overflows too, but its result is not read.
- `highest + 1 - digits as i128` in `binary`, at either bound. Its result decides only the value, which is not kept for a rejected literal, so a release build still answers as the oracle does.

A debug build panics at each of the three: "attempt to subtract with overflow" at `src/parser/literals.rs:196` and `:288`, "attempt to add with overflow" at `:285` and `:288`.

javac's rule: it hands the literal to `Float.valueOf` or `Double.valueOf`, and reports "too small" when the result is zero although some digit of the significand is not zero, "too large" when it is infinite. `FloatingDecimal` accumulates the digits of the exponent in a `long` clamped at 10^10 (`appendDecDigit`), and negates it for a `-`. An exponent that large in magnitude gives zero or infinity, whatever the significand's digits, since the adjustment for the point is four times a count of digits that a source file bounds. A significand whose digits are all zero gives zero before the exponent is looked at.

Measured at master 9a659568, each as the initializer of `Object x` in `class A { }`, with `MIN` for 170141183460469231731687303715884105728 and `MAX` for 170141183460469231731687303715884105727:

| literal | oracle | jeer, release | jeer, debug |
| --- | --- | --- | --- |
| `0x.00000000001p-MIN` | too small | too large | panics |
| `0x.00000000001p-MINf` | too small | too large | panics |
| `0x.1p-MIN` | too small | too large | panics |
| `0x.00000000001p-170141183460469231731687303715884105685` | too small | too large | panics |
| `0x.00000000001p-170141183460469231731687303715884105684` | too small | too small | panics |
| `0x1p-MIN` | too small | too small | panics |
| `0x1p-MAX` | too small | too small | panics |
| `0x.0p-MIN` | formats | formats | panics |
| `0x0p-MIN` | formats | formats | panics |
| `0x3pMAX` | too large | too small | panics |
| `0x2pMAX` | too large | too small | panics |
| `0x10pMAX` | too large | too small | panics |
| `0x10p170141183460469231731687303715884105724` | too large | too small | panics |
| `0x10p170141183460469231731687303715884105723` | too large | too large | panics |
| `0x1pMAX` | too large | too large | panics |
| `0x1.8pMAXf` | too large | too large | panics |
| `0x3p170141183460469231731687303715884105726` | too large | too large | panics |

All three agree on `0x.00000000001p-170141183460469231731687303715884105729` and `0x3p170141183460469231731687303715884105728` (outside `i128`), on `0x1p-10000000000`, `0x1p10000000000`, `0x1p-9999999999`, `0x1p9999999999`, `0x.1p-9223372036854775808`, `0x.1p9223372036854775807`, `0x1p-99999999999999999999999999999999999999999999`, `0x1p99999999999999999999999999999999999999999999`, and on `0x0pMAX` and `0x0p99999999999999999999999999999999999999999999`, which format.

## Done when
- The exponent is clamped as javac clamps it, before any arithmetic on it, so that no exponent of any length overflows: neither a debug nor a release build wraps or panics
- Every literal of the table has a white-box case, and one rejection of each sign that jeer answers differently today has an oracle fixture with its message
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
