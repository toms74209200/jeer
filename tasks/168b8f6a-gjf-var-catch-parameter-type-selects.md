# Add fixtures of catch parameter types that start with `var` and have selects

Bounded context: `gjf` (`src/gjf/`). Found in task 168b8f5d, which ports GJF's `isVar` check (JavaInputAstVisitor 3819-3831) to formal parameters and record components in `typed_parameter`. A catch parameter goes through `typed_declared` instead, which task 168b8f5e3 gave the same check for lambda parameters, so jeer already refuses these cases; nothing guards them yet. Sorted after task 168b8f6, which covers the patterns that `typed_declared` also prints.

GJF's declareOne prints only `var` when the first token of the type is `var` (and the name is not `var`), so its token check fails on the name against the type's next token. jeer ports this in `typed_declared`, and a union type reaches it through the last alternative's `typed_declared` call. Each case wrapped in `class A {\n  void m() {\n    try {\n    } catch (...) {\n    }\n  }\n}\n`, checked with `scripts/oracle.sh gjf`, JDK 25, and `jeer --stdin --profile gjf`:
- `catch (var.x e)`: oracle `L4 google-java-format(google-java-format) error: expected token: '.'; generated e instead`; jeer `4:14: expected token: '.'; generated e instead`
- `catch (A | var.x e)`: oracle `L4 google-java-format(google-java-format) error: expected token: '.'; generated e instead`; jeer `4:14: expected token: '.'; generated e instead`
- `catch (var.x var)` and `catch (A | var.x var)`: the oracle and jeer both format them unchanged, as `isVar` does not hold for a name `var` (jeer's `named_var`)

## Done when
- A fixtures commit first adds a rejected fixture for each of `catch (var.x e)` and `catch (A | var.x e)`, and one formatted fixture holding `catch (var.x var)` and `catch (A | var.x var)`
- The rejected fixtures have rows in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`, and the formatted fixture a row in `when_format_with_oracle_fixtures_then_returns_what_google_java_format_returns`
- Every fixture and the dev corpus pass
