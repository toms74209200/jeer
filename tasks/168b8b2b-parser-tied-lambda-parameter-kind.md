# Read explicit lambda parameters with their kind tied to the list

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). After task 168b8b2a, which prints explicit lambda parameters by their kind.

`Declarations` (`src/parser/lambdas.rs`) holds the listed parameters and their kind as two independent options, `listed: Option<Listed<Explicit>>` and `kind: Option<Kind>`. The parser sets them together (`Classified::Empty` gives neither, `Classified::Uniform` gives both), but the type allows a list without a kind or a kind without a list, so the printer (`src/parser/pretty.rs`, `operand`) matches `Some(Kind::Explicit | Kind::Implicit) | None` for a case that cannot happen (the sum-types finding on task 168b8b2a). Tying them, as `listed: Option<(Kind, Listed<Explicit>)>`, changes a field gjf reads, so the change is staged (docs/development.md §8.7): this task adds the tied form beside the old one, task 168b8b2c moves gjf to it, and task 168b8b2d removes the old form.

This task adds `impl<'a> From<&'a Declarations> for Option<(Kind, &'a Listed<Explicit>)>`, whose body is `declarations.kind.zip(declarations.listed.as_ref())`, and the printer reads it: `match Option::from(declarations.as_ref())` with the arms `None`, `Some((Kind::Var, ..))` and `Some((Kind::Explicit | Kind::Implicit, ..))`, and no arm for a kind without a list. A trait impl, not an inherent method, as `sg/rules/functions.yml` refuses an inherent function whose body is one expression (the scratch copy's first cut, `fn parameters(&self)`, stopped there at the pre-commit hook).

Checked on a scratch copy of HEAD 1663529 (a worktree, removed): this stage alone passes `cargo check`, `scripts/lint.sh` and the pre-commit hook, and breaks no gjf site, as the old fields stay.

## Done when
- `From<&Declarations> for Option<(Kind, &Listed<Explicit>)>` is added in `src/parser/lambdas.rs`, and the printer reads explicit lambda parameters only through it, without the `| None` arm, with no behavior change
- docs/design.md §7.1 names the impl among the `lambdas` API gjf reads
- `when_expression_with_each_type_test_target_then_returns_its_tree_or_javac_s_error` keeps its explicit lambda rows passing
- Every fixture and the dev corpus pass
