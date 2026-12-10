# Print annotations as javac's Pretty does in the parser

Bounded context: `parser` (`src/parser/`). Split from task 168b8b1, first of the two stages that move gjf's printer into the parser (168b8b0a-168b8b0b).

Task 168b8b1 reports javac's crash `Unexpected type tree: <tree> (...)`, whose tree is printed by javac's Pretty. The only printer of parser trees is gjf's (`src/gjf/visitor/pretty.rs` and `pretty/floating.rs`, about 930 lines), which prints an annotated segment call's annotations for GJF's AssertionError message (`pretty::annotation`, read in `src/gjf/visitor/selectors.rs`) and returns `Unformatted::Deferred` for the trees it does not print yet. The parser cannot read gjf, so the printer moves into the parser in two stages of one context each (docs/development.md §8.7): the parser adds the whole printer with the reader gjf uses (this task), and gjf reads it and deletes its own right after (168b8b0b), so every line this task adds has a production reader one task later. The parser's crash then adds its own reader of tested types where its caller lands (168b8b1).

The cut was checked on a scratch copy of master 282d71f: the whole printer copied into `src/parser/pretty.rs` with the annotation reader below, and gjf's move of 168b8b0b, each passed `cargo check` and `scripts/lint.sh` on their own, and the tests passed after the move. A prototype of the crash on that copy printed every example of task 168b8b1 with the oracle's text.

This task adds `src/parser/pretty.rs` (and `src/parser/pretty/floating.rs`, with its tests) with:
- the whole of gjf's printer, ported with its text: types, expressions, operands, selectors, calls, references, creators, `super`, and the `floating` module
- `pub(crate) struct Unprinted;`, the failure for a tree the printer does not print yet, in the cases where gjf's printer returns `Unformatted::Deferred` (a lambda, a switch expression, an array creator, ...)
- `pub(crate) struct Printing<'a>(pub(crate) &'a Annotation, pub(crate) &'a Translated);` and `impl TryFrom<Printing<'_>> for String` (`type Error = Unprinted`), which prints an annotation as gjf's `pretty::annotation` does. It is a trait impl on `String` because rustc's `dead_code` passes it until gjf reads it in the next task, while a `pub(crate)` function fails clippy `-D warnings` (checked on the scratch copy)

## Done when
- `String::try_from(Printing(..))` prints every annotation gjf's printer prints, with the same text and the same `Unprinted` cases, with a small test table in `src/parser/pretty.rs` over annotations read from source, among them the annotation values of gjf's segment call annotation fixtures (`reject-annotated-segment-call-annotation-*`), and every production line it adds runs in a small test
- docs/design.md §7.1 lists `Printing`, `Unprinted` and the impl among the parser's API
- Every fixture and the dev corpus pass
