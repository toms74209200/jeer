# Print this, qualified this, array accesses, assignments, calls on literals and explicit type arguments in segment call annotation values

Bounded context: `gjf` (`src/gjf/`). Found by the review of task 168b4e1.

Task 168b4e1 prints names, literals and calls on names among an annotation's values in GJF's AssertionError of a call on an annotated segment, and defers any other expression value. javac's Pretty prints `this`, a qualified `this` (`x.this`), an array access (`x[0]`), an assignment as a call's argument (`x(y = 1)`), a call on a literal (`"s".length()`) and a call with explicit type arguments (`y.<T>z()`) with its expression printer. jeer defers `a.@A(this) b();`, `a.@A(x.this) b();`, `a.@A(x[0]) b();`, `a.@A(x(y = 1)) b();`, `a.@A(y.<T>z()) b();` and `a.@A("s".length()) b();` (`when_format_with_constructs_of_later_tasks_then_returns_deferred`) where GJF rejects each with an AssertionError; oracle fixtures first

## Done when
- Oracle fixtures of calls on segments whose annotation values are `this`, a qualified `this`, an array access, a call with an assignment argument, a call with explicit type arguments and a call on a literal are added in a fixtures commit first, and pass, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- `a.@A(this) b();`, `a.@A(x.this) b();`, `a.@A(x[0]) b();`, `a.@A(x(y = 1)) b();`, `a.@A(y.<T>z()) b();` and `a.@A("s".length()) b();` are no longer cases of `when_format_with_constructs_of_later_tasks_then_returns_deferred`
- Every fixture and the dev corpus pass
