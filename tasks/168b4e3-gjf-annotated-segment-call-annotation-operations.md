# Print operations in annotation values of the AssertionError of a segment call

Bounded context: `gjf` (`src/gjf/`). Split from task 168b4e1.

Task 168b4e1 prints names, literals and calls on names among an annotation's values in GJF's AssertionError of a call on an annotated segment, and defers any other expression value. javac's Pretty prints a unary operation (`-'a'`, `-0x10`, `!x`, and `-0` and `-0L`, which javac scans in radix 8 and so never folds into a negative literal: GJF prints `-0` and `-0L`), a binary operation (`1 + 2`), a conditional, a cast, a parenthesized expression (`-(0)` prints `-(0)`), a class literal or a selector after a call with its expression printer, adding the parentheses its precedences ask for. jeer defers `a.@A(1 + 2) b();` (`when_format_with_constructs_of_later_tasks_then_returns_deferred`) where GJF rejects it; oracle fixtures first

## Done when
- Oracle fixtures of calls on segments whose annotation values are unary, binary and conditional operations, casts, parenthesized expressions and class literals are added in a fixtures commit first, and pass, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- `a.@A(1 + 2) b();` is no longer a case of `when_format_with_constructs_of_later_tasks_then_returns_deferred`
- Every fixture and the dev corpus pass
