# Parse a text once across the formatting passes

Bounded context: `pipeline` (`src/pipeline.rs`). Depends on task 217f.

A file that needs formatting goes through the steps again until its text settles, and `--check` runs them once more. A step takes a text and gives a text, so what a pass has parsed is lost at its end: for `class A { }` the first pass ends with the parse of its output in hand, and the second pass parses that same text again. After task 217b a settled text costs one parse for each pass.

## Done when
- A pass that starts from the text the last one ended with uses its parse, or a measured reason why the steps must stay functions from text to text is written in the task that replaces this one
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the hook sample and no regression in any other row
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
