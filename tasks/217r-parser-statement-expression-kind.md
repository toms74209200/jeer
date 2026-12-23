# Take the kind of a statement expression without projecting it

Bounded context: `parser` (`src/parser/blocks.rs`, `src/parser/projection.rs`).

`statement_expression` in `src/parser/blocks.rs` clones the `Assigned` it has read and projects the clone to a `Tree`, only to look at the kind of its root: an assignment, a postfix, a method call, a creation or a prefix increment is a statement, anything else is rejected with "not a statement". The resource of a try statement does the same in the same file to tell a name or a field access from the rest. The tree is used once more, for the position of the message, when the expression is rejected.

At master 0247c097, which has task 217p, `statement_expression` with what it calls is 83.8M instructions over the cold sample: the projection 46.8M, the clone 26.2M and dropping the projected tree 9.8M. Measured upper bound: 76.5M, 2.6% of the cold sample (2959.1M to 2882.6M), 6.8% of the p99 file ToStringBuilderTest.java (246.5M to 229.8M); the p50 file ECParameterSpec.java (6.9M) and the p90 file Process.java (76.6M) have no statement worth the difference. No file of the sample has an expression as a try resource. The prototype skipped the check, so it accepts what must be rejected: it bounds the gain and is no lead for the code.

The design problem: the kind of the root must come from the projection's own rules. A second function that reads the kind off `Assigned`, `Operation`, `Operand`, `Named` and the selectors would repeat what `src/parser/projection.rs` decides for each of them, and the two would drift. Either the projection states the kind of a root apart from building its children and both use that, or the parse carries the kind in its result.

Numbers are instructions (callgrind) over the cold sample of `scripts/benchmark.sh`, every 50th dev corpus file by size: 2959.1M for its 114 files at master 0247c097. "Measured" means a throwaway prototype; "guessed" means read off the profile.

## Done when
- An accepted statement expression or resource is neither cloned nor projected; a rejected one keeps its message and position
- The kind of a root is decided in one place
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
