# Report GJF's token check on term3Rest's dropped annotations

Bounded context: `gjf` (`src/gjf/`), with the parser's drop of the annotations (`src/parser/`) as its own task first if the visitor needs it. Split from task 168b4 so that slice stays small.

GJF's token check on term3Rest's dropped annotations (task 164d and its review, checked on the oracle): javac's term3Rest reads annotations before `[`, `.` and `::` and drops them, so these pass javac and fail GJF's token check (`expected token: '@'; generated [ instead`, `... generated : instead`) at the unconsumed `@`: `x = f() @A [0];`, `x = f() @A ::g;`, `x = a[0] @A [1];`, `x = a.b[0] @A [1];`, `x = f()[0] @A [1];`, `x = this @A [0];`, `x = new A() @A [0];`, `x = int.class @A [0];`, `x = a.b() @A [0];`, `x = "s" @A ::length;`, `x = (a) @A ::m;`, `a.@A b[0] @B [1] = 1;`, and `x = f() @A` with `[0];` on the next line. jeer's parser rejects term3Rest's annotations at the `@` (`illegal start of expression`, the oracle's line) until the visitor reproduces the check: then the parser drops them as javac does, the visitor reports GJF's message at the unconsumed `@`, and reject-annotation-before-{index,method-reference} report GJF's message.

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures commit first
- reject-annotation-before-{index,method-reference} report GJF's message, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every fixture and the dev corpus pass
