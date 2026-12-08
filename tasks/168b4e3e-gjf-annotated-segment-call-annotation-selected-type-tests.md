# Print type tests of selected, argued and referenced types in segment call annotation values

Bounded context: `gjf` (`src/gjf/`). Split from task 168b4e3b.

Task 168b4e3b prints type tests among an annotation's values in GJF's AssertionError of a call on an annotated segment, and defers a tested type that javac reads past its type as an expression: a select after an array type (`B[].x`), type arguments after an array type (`B[]<T>`) and a method reference (`B<T>[]::m`), with or without a binding or record pattern. javac's Pretty prints each with its expression printer (visitSelect, visitTypeApply, visitReference), and its insertAnnotationsToMostInner puts a pattern's leading annotations inside such a type, not before it. jeer defers `a.@A(x instanceof B[].x) b();` and `a.@A(x instanceof B<T>[]::m) b();` (`when_format_with_constructs_of_later_tasks_then_returns_deferred`) where GJF rejects each with an AssertionError. Method references are task 168b4e3c, so this task sorts after it

## Done when
- The fixtures `reject-annotated-segment-call-annotation-selected-type-tests` and `reject-annotated-segment-call-annotation-reference-type-tests`, added skipped by task 168b4e3b, pass, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- An oracle fixture of such a tested type after leading annotations (`a.@A(x instanceof @B B[].x) b();` or what the oracle accepts of that shape) is added in a fixtures commit first, and passes
- `a.@A(x instanceof B[].x) b();` and `a.@A(x instanceof B<T>[]::m) b();` are no longer cases of `when_format_with_constructs_of_later_tasks_then_returns_deferred`
- Every fixture and the dev corpus pass
