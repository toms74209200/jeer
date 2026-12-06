# Format the simple statements from the typed tree

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

GJF's JavaInputAstVisitor ported over the new parser's types (tasks 161 to 167) instead of the first parser's `Node`: each visit takes the construct's type, so a shape it cannot hold is not representable and no visit checks a shape again or defers (`Unformatted::Deferred`). It replaces the `Node` visitor's procedures for these constructs, hands what it does not visit yet to the `Node` visitor by its token span, and reads an expression through the parser's projection into `Node` until task 168b, so it runs on every fixture and the dev corpus from its first commit. The parser exposes the types it reads since task 167k (docs/design.md §7.1); a type it needs that is not exposed yet is exposed in a parser task first.

A block used as a statement (visitBlock for a nested `{ ... }`, found in the review of task 168a4), return, break, continue, throw, assert, synchronized and the empty statement (visitReturn, visitBreak, visitContinue, visitThrow, visitAssert, visitSynchronized, visitEmptyStatement); their expressions go to the `Node` visitor until task 168b. The `Node` visitor's procedures for statements the typed tree reaches are gone at the end of task 168a4e; those for statements inside an expression stay until task 168b, as the parser holds expressions as `Tree` until task 167m.

This task's first part visits these from a block's statements; the ones a loop, an if or a label embeds go with the statement that embeds them (tasks 168a4b and the labeled statement's embedded statement, which this task visits through the `Node` visitor until then). Cleanups remove an empty statement in a block before the formatter, so the typed block hands one to the `Node` visitor.

## Done when
- Every simple statement is visited from the typed tree, with no deferral
- Every fixture and the dev corpus pass
