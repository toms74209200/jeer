# Parse a case with many labels in near-linear time

Bounded context: `parser` (`src/parser/case_labels.rs`).

`case 0, 1, ..., n ->` takes 2.87 times the instructions per byte (input and output) when n grows from 2000 to 8000 (0.114 s to 1.506 s, measured at b858dfe1). The function that grows is `labels`.

## Done when
- The shape takes at most 1.25 times the instructions per byte at n = 8000 over n = 2000
- `scripts/check-parse-scaling.sh` has the shape
- The dev corpus still matches every file
