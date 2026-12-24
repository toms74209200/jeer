# Format nested calls and long chains in near-linear time

Bounded context: `gjf` (`src/gjf/visitor.rs`, `src/gjf/visitor/`). Depends on task 217.

It comes after task 217p. Its effect on the dev corpus is about 0.3% of the instructions.

`scripts/benchmark.sh` asks for at most 1.25 times the instructions per byte (input and output) when the input grows four times, as n log n would take. Three shapes take more, measured on master at f685861f:

| shape | n | instructions | bytes | instructions per byte |
|---|---|---|---|---|
| nested calls `f(f(...1))` | 250 to 1000 | 334.1M to 18083.5M | 128803 to 2015053 | 3.46x |
| method chain `a.b(c).b(c)...` | 1000 to 4000 | 144.2M to 1418.1M | 19054 to 76054 | 2.46x |
| operator chain `1 + 1 + ...` | 2000 to 8000 | 111.6M to 953.5M | 16953 to 67683 | 2.14x |

The functions whose own instructions grow faster than the input and the output, under callgrind with the code inlined into them counted as theirs. No other function with 0.01% or more grows over 1.25 times per byte:

| shape | function | part at the larger n | growth | per byte |
|---|---|---|---|---|
| calls | `Visitor::short_items`, with `Visitor::actual_size` inlined | 48.2% | 63.0x | 4.03x |
| calls | `Visitor::dotted`, with `Visitor::regular_dot` inlined | 48.2% | 63.0x | 4.03x |
| method chain | `Visitor::dotted`, with `Visitor::regular_dot` inlined | 69.8% | 15.9x | 3.99x |
| method chain | `Visitor::typed_selectors` | 10.1% | 15.7x | 3.93x |
| operator chain | `operators::split` | 71.7% | 15.8x | 3.95x |

- Calls: `Visitor::actual_size` counts the UTF-16 units of the whole span of an argument, at every level of the nesting. After the first pass that span holds the indentation too, so the text is quadratic in n and the counting cubic. `short_items` only asks whether the size reaches 10.
- Calls and method chain: `Visitor::regular_dot` adds the UTF-16 units from the start of the chain to the end of each link to a length, so it counts the whole chain again at each link, and a call nested in an argument is a chain of one link that spans the rest of the nesting. The length is only compared with 4.
- Method chain: the fold of `typed_selectors` puts each selector in front of all the later ones by collecting a new `Vec<Field>` at each step.
- Operator chain: `operators::split` collects the operands of its left side into a new `Vec` at each operator.

## Done when
- `scripts/benchmark.sh` reports `pass` for every growing input, instructions and peak memory
- The dev corpus still matches every file
