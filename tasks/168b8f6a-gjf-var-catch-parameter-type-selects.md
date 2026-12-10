# Reject a catch parameter type that starts with `var` and has selects, as GJF does

Bounded context: `gjf` (`src/gjf/`). Found in task 168b8f5d, which ports GJF's `isVar` check (JavaInputAstVisitor 3819-3831) to formal parameters and record components in `typed_parameter`; a catch parameter goes through `typed_declared` instead, whose `var` arm takes only the lone type `var`. Sorted after tasks 168b8f5e3 and 168b8f6, which change the same `typed_declared` for lambda parameters and patterns.

GJF's declareOne prints only `var` when the first token of the type is `var` (and the name is not `var`), so its token check fails on the name against the type's next token. Checked with `scripts/oracle.sh gjf`, JDK 25, and `jeer --stdin --profile gjf`:
- `class A { void m() { try {} catch (var.x e) {} } }`: oracle `L1 google-java-format(google-java-format) error: expected token: '.'; generated e instead`; jeer formats it as `} catch (var.x e) {`

## Done when
- jeer refuses the case above with the oracle's message, in a rejected fixture added in a fixtures commit first, skipped, with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every fixture and the dev corpus pass
