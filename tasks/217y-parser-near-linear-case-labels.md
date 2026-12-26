# Parse a case with many labels in near-linear time

Bounded context: `parser` (`src/parser/case_labels.rs`).

Instructions per byte (input and output) of the profile `gjf` at 4n over n, and the wall time, measured at e546721d8:

| shape | n | ratio | time |
| --- | --- | --- | --- |
| `case 0, 1, ..., n ->` | 2000 to 8000 | 2.98 | 0.051 s to 0.686 s |
| `case A0, A1, ... ->` | 2000 to 8000 | 2.95 | 0.053 s to 0.671 s |
| `case "a0", "a1", ... ->` | 2000 to 8000 | 3.01 | 0.050 s to 0.690 s |
| `case B0 _, B1 _, ... when b ->` | 2000 to 8000 | 2.59 | 0.061 s to 0.748 s |
| `case R(int a0), R(int a1), ... when b ->` | 1000 to 4000 | 3.52 | 0.115 s to 1.583 s |
| `case (a0), (a1), ... ->` | 1000 to 4000 | 3.49 | 0.085 s to 1.226 s |
| `case B0 b when b.c() -> {} case B1 ...` | 1000 to 4000 | 0.94 | 0.029 s to 0.134 s |
| `case 0: case 1: ...` | 2000 to 8000 | 0.94 | 0.018 s to 0.076 s |

`labels` reads the labels after a comma by a call of its own and copies all of them behind the label before the comma, so n labels cost n * n / 2 copies. Many `case` groups are near-linear already, and so is every nested switch.

In the rows of record patterns and of parentheses `analyzePattern` of `JavacParser` (JDK 25) itself reads from each label to the end of the list, and `analyze` ports it. That part stays.

## Done when
- Each list of labels that `analyzePattern` does not read to its end takes at most 1.25 times the instructions per byte at 4n over n
- `scripts/check-parse-scaling.sh` has the shape
- The dev corpus still matches every file
