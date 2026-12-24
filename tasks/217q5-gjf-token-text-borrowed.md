# Borrow the text of a token and scan token texts as bytes

Bounded context: `gjf` (`src/gjf/visitor.rs`, `src/gjf/input.rs`, `src/gjf/doc.rs`).

Three places spend instructions on every token for what its bytes already say. Measured at 4eca19f2 on ModuleDescriptor.java, the third largest count in the sample of `scripts/benchmark.sh` (206.1M instructions and 139598 heap blocks cold; the p99 file is now ToStringBuilderTest.java):

- `Visitor::token` asks `Translated::decoded` for an owned `String` of every token (15548 blocks, the largest allocation site by count) and makes a `String` of each punctuation character (8342 blocks). A token without a backslash is its own decoded text, as `cleanups::in_jls_order` already knows, so `gjf` can borrow it with no change in `lexer` (the prototype borrowed it through a new accessor of `Translated`; that would be a second context and is not part of this task)
- `input::toks` and `input::build` search each piece for a line break with the pattern searcher (`rfind`, `matches`, `contains`) and count its UTF-16 units by encoding it: 8.3M and 5.1M instructions of their own in the two passes (6.5% of 206.1M), the pieces' scans being a part of that
- `doc::first_break` and `Doc::width` do the same for each text of the document, once when a group is built and once when it is laid out (1.5M and 1.2M)

A prototype at a642e34e that borrows the decoded text, scans for line breaks as bytes and takes the length of an ASCII text as its width gave the same output for all 5717 files of the dev corpus. Its numbers are of that commit; the cold sample of 4eca19f2 counts 2551.5M (p50 5.98M, p90 59.97M, p99 211.17M):

| | a642e34e | prototype |
|---|---|---|
| cold sample, instructions | 2793.0M | 2715.5M (0.972x) |
| cold p50 / p90 / p99 | 6.80M / 73.47M / 224.70M | 6.58M / 71.88M / 220.28M |
| cold wall, ModuleDescriptor.java, median of 40 | 47.1 ms | 45.7 ms |

## Done when
- `Visitor::token` makes no `String` of the text of a punctuation, identifier, keyword or literal token without a unicode escape. A text block still makes its stripped lines, and what `Builder::add` keeps is not part of this task
- `scripts/benchmark.sh` shows the cold sample at 0.98x of its merge-base or less
- The dev corpus still matches every file
