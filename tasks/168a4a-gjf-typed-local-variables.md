# Format local variables from the typed tree

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

GJF's JavaInputAstVisitor ported over the new parser's types (tasks 161 to 167) instead of the first parser's `Node`: each visit takes the construct's type, so a shape it cannot hold is not representable and no visit checks a shape again or defers (`Unformatted::Deferred`). It replaces the `Node` visitor's procedures for these constructs, hands what it does not visit yet to the `Node` visitor by its token span, and reads an expression through the parser's projection into `Node` until task 168b, so it runs on every fixture and the dev corpus from its first commit. The parser exposes the types it reads since task 167k (docs/design.md §7.1); a type it needs that is not exposed yet is exposed in a parser task first.

Local variable declarations (visitVariables for a local: the modifiers' annotations, the type or `var`, the declarators, their dimensions and initializers), in a block, in a for statement's init and as an enhanced for's variable (visitEnhancedForLoop, moved here from task 168a4f as its variable is a local declaration) and as a try statement's resources (the resources of visitTry, moved here from task 168a4c as a resource is a local declaration); the initializers go to the `Node` visitor until task 168b.

The cases the first parser's visitor tasks held, oracle against it, with their fixtures where they have one:
- an implicit var with annotated dimensions: the twenty-one reject-*var-annotated-array-* fixtures, reject-var-annotated-array-after-{brace,final,for}-line among them, GJF's token check at its last sync; `final var x @A [] = null;` (`L2 ... expected token: '@'; generated = instead`, no fixture yet) (157d)
- a try resource's declarator dimensions: `try (A` then `x[] = null) {}` joins to one line (157k, no fixture yet)

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first, and the fixtures above pass with their skip markers deleted, each rejected one (GJF's token check at its last sync) with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every local variable declaration and enhanced for statement is visited from the typed tree, with no deferral
- Every fixture and the dev corpus pass
