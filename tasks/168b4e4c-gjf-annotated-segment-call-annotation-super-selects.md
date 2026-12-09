# Print super field accesses and calls in segment call annotation values

Bounded context: `gjf` (`src/gjf/`). Found by the review of task 168b4e4a.

Task 168b4e4a prints a reference on `super` and on a qualified `super` (`super::m`, `x.super::m`) among an annotation's values in GJF's AssertionError of a call on an annotated segment. The other forms of `super` are still deferred: a field access (`a.@A(super.f) b();`, `a.@A(x.super.f) b();`) and a method call (`a.@A(super.m()) b();`, `a.@A(super.<T>m()) b();`, `a.@A(x.super.m()) b();`). javac's Pretty prints them with its expression printer (visitSelect and visitApply on a `super` identifier or a qualified `super`), where GJF rejects each with an AssertionError. In `operand` of `src/gjf/visitor/pretty.rs` only the `SuperSuffix::Reference` arms of `Head::Super` and `Qualified::Super` print; oracle fixtures first

## Done when
- Oracle fixtures of calls on segments whose annotation values are a field access and a method call on `super` and on a qualified `super` are added in a fixtures commit first, and pass, each with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- `a.@A(super.f) b();`, `a.@A(super.m()) b();`, `a.@A(x.super.f) b();` and `a.@A(x.super.m()) b();` are not deferred
- Every fixture and the dev corpus pass
