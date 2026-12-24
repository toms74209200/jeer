# Use the parse of the last pass in the next one

Bounded context: `gjf` (`src/gjf.rs`). Depends on task 217f.

A file that needs formatting goes through the steps again until its text settles. The first pass ends with the parse of its output in hand, and the second parses that text again. The step itself can keep its last parse, so `pipeline` need not change.

Measured: 1.2% of the cold sample and 0.7% of the hook sample, up to 12% of a file, and nothing where the import steps change the text.

Numbers are instructions (callgrind) at master 2e85a108 over the 114 files of `scripts/benchmark.sh`, every 50th dev corpus file by size: 2829.1M cold (`--stdin`), 4692.4M for the hook (format the file, then `--check`). The p50, p90 and p99 files take 6.8M, 76.4M and 224.7M cold. "Measured" means a throwaway prototype whose instruction counts were compared with master's file by file.

Of the 114 files, 60 settle in the first pass and parse once. The other 54 parse three times: the source, the output of the layout, and the text the second pass starts from. In 29 of them the import steps leave the layout's output alone, so the third parse reads the text of the second: 33.9M. In the other 25 the import steps change the text after the parse, and the second pass starts from a text nobody parsed.

Under `gjf-reflow` the step also drops the parse it made to look for long strings: 3005.9M cold, 2.0% measured.

Parsing is 708.9M of the cold sample (25.1%), 688.2M of it the parses of the source and of each pass's text.

## Where a text is read twice
Costs are those of the 29 files, as shares of the cold and the hook sample.

- The parse of the first pass's output, lexing and the split into tokens included, at the start of the next pass: 33.9M, 1.2% and 0.7%. This task
- `input::toks` of that output, built for the import order at the end of the pass and again by `input::build` in the next: 5.3M, 0.2% and 0.1%. A `Tok` borrows the text, so it cannot outlive the call that owns the text; left out
- `unused_imports::kept` with `imports::ordered` on that output at the end of both passes, the references of its doc comments parsed twice: 22.2M, 0.8% and 0.5%. This is the work of the later pass on its own text, not a parse of it; left out
- `reflow_strings` builds the input of a text that `format` built it for in the same call, when a long string can be wrapped: at most 20M of the `gjf-reflow` sample (0.7%), where 11 texts have one. The input borrows a text that `format` gives away; left out
- `reflow_strings` parses the wrapped text to compare its tree, and the next pass parses it again: only files whose strings are wrapped; left out
- `cleanups::reorder_modifiers` lexes the text of the cleanups and builds its input, and the parse that follows does both again when the modifiers were in order: no file of the sample
- `imports::reorder` lexes the text without its unused imports, and the next pass lexes it again when the order was right: 25 files at most, a lexing each (lexing is 2.7% of the sample)
- A text rejected in a later pass is run through the step once more by `pipeline` for its message: rejected files only, none in the samples

## Done when
- A pass that starts from the text the last one ended with uses its parse, under `gjf` and `gjf-reflow`
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
