# Take the kind of a statement expression without projecting it

Bounded context: `parser` (`src/parser/blocks.rs`, `src/parser/projection.rs`).

`statement_expression` in `src/parser/blocks.rs` clones the `Assigned` it has read and projects the clone to a `Tree`, only to look at the kind of its root: an assignment, a postfix, a method call, a creation or a prefix increment is a statement, anything else is rejected with "not a statement". The resource of a try statement does the same in the same file to tell a name or a field access from the rest. The tree is used once more, for the position of the message, when the expression is rejected.

At master d5910914 the projection called from `statement_expression` is 46.8M instructions over the cold sample and the clone 26.2M, before the allocator's share of dropping both. Measured upper bound: 76.3M, 2.6% of the cold sample (2959.1M to 2882.8M on top of task 217p), 6.3% of the p99 file ToStringBuilderTest.java (246.1M to 230.7M). The prototype skipped the check, so it accepts what must be rejected: it bounds the gain and is no lead for the code.

The design problem: the kind of the root must come from the projection's own rules. A second function that reads the kind off `Assigned`, `Operation`, `Operand`, `Named` and the selectors would repeat what `src/parser/projection.rs` decides for each of them, and the two would drift. Either the projection states the kind of a root apart from building its children and both use that, or the parse carries the kind in its result.

Numbers are instructions (callgrind) over the cold sample of `scripts/benchmark.sh`, every 50th dev corpus file by size: 3189.8M for its 114 files at master d5910914, 2959.1M with task 217p. "Measured" means a throwaway prototype; "guessed" means read off the profile.

## Done when
- An accepted statement expression or resource is neither cloned nor projected; a rejected one keeps its message and position
- The kind of a root is decided in one place
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
