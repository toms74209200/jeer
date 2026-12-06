# Format type declarations from the typed tree

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

GJF's JavaInputAstVisitor ported over the new parser's types (tasks 161 to 167) instead of the first parser's `Node`: each visit takes the construct's type, so a shape it cannot hold is not representable and no visit checks a shape again or defers (`Unformatted::Deferred`). It replaces the `Node` visitor's procedures for these constructs, hands what it does not visit yet to the `Node` visitor by its token span, and reads an expression through the parser's projection into `Node` until task 168b, so it runs on every fixture and the dev corpus from its first commit. The parser exposes the types it reads since task 167k (docs/design.md §7.1); a type it needs that is not exposed yet is exposed in a parser task first.

Classes, interfaces, enums, records and annotation types (visitClassDeclaration, visitEnumDeclaration, visitRecordDeclaration, visitAnnotationType): modifiers, type parameters, extends, implements and permits clauses, and the body's members in order with GJF's blank lines; the members themselves go to the `Node` visitor until task 168a3.

The cases the first parser's visitor tasks held, oracle against it, with their fixtures where they have one:
- an annotation type with type parameters or an extends clause (task 166c, checked on the oracle): javac's interfaceDeclaration reads both after `@interface`, and GJF's token check rejects `@interface A<T> extends B {}` (`expected token: '<'; generated { instead`), where jeer formats it; oracle fixture first

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first, and the fixtures above pass with their skip markers deleted, each rejected one (GJF's token check at its last sync) with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every type declaration is visited from the typed tree, with no deferral
- Every fixture and the dev corpus pass
