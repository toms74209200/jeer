# Format nested calls and long chains in near-linear time

Bounded context: `gjf` (`src/gjf/visitor.rs`, `src/gjf/visitor/`). Depends on task 217.

It comes after task 217p. Its effect on the dev corpus is about 0.3% of the instructions.

`scripts/benchmark.sh` asks for at most 1.25 times the instructions per byte (input and output) when the input grows four times, as n log n would take. Three shapes take more:

| shape | n | instructions per byte |
|---|---|---|
| nested calls `f(f(...1))` | 250 to 1000 | 2.53x |
| method chain `a.b(c).b(c)...` | 1000 to 4000 | 1.46x |
| operator chain `1 + 1 + ...` | 2000 to 8000 | 1.32x |

The functions that grow faster than the input and the output, by the instructions of their own code:

| shape | function | part at the larger n | growth |
|---|---|---|---|
| calls | `Visitor::short_items` | 43.6% | 63x |
| calls | `Visitor::dotted` | 43.6% | 63x |
| method chain | `Visitor::dotted` | 35.2% | 15.9x |
| method chain | collecting the `Vec<Field>` of `typed_selectors` | 7.4% | 15.8x |
| operator chain | collecting the `rest` of `operators::split` | 32.3% | 16.0x |

- Calls: `Visitor::actual_size` counts the UTF-16 units of the whole span of an argument, at every level of the nesting. After the first pass that span holds the indentation too, so the text is quadratic in n and the counting cubic. `short_items` only asks whether the size reaches 10.
- Chains: `typed_selectors` and `operators::split` put one element in front of all the later ones by collecting a new `Vec` at each step.

## Done when
- `scripts/benchmark.sh` reports `pass` for every growing input, instructions and peak memory
- The dev corpus still matches every file
