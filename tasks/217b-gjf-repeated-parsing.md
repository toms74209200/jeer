# Parse a text once in each formatting pass

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/unused_imports.rs`, `src/gjf/imports.rs`, `src/gjf/cleanups.rs`). Depends on task 217a.

`scripts/benchmark.sh` asks for a post-edit hook (format, then `--check`) under 20 ms, judged as 100.0M instructions. Over every 50th dev corpus file by size it takes 46.5M at p50, 447M at p90 and 1620M at p99.

One pass of `gjf::step` reads the whole file four times: `step` parses it, `cleanups::reorder_modifiers` scans it, `unused_imports::remove` parses the formatted text again and `imports::reorder` scans that once more. The part of the instructions of the sample spent in each, callees included:

| function | instructions |
|---|---|
| `parser::parse`, all callers | 47.5% |
| `unused_imports::remove`, with its parse | 28.7% |
| `format_cleaned` | 24.6% |
| `cleanups::reorder_modifiers` | 10.6% |
| `imports::reorder` | 6.6% |

For the p99 file the parse in `step` is 26.1% and the one in `unused_imports::remove` 26.2%. A file that needs formatting goes through two passes, so it is read eight times.

## Done when
- A pass over a file parses each text it holds once and scans no text that a parse has already scanned
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the hook sample and no regression in any other row
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
