# Keep the expressions inside statements and declarations typed

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Statements and declarations hold their expressions as the projected `Tree` (`Condition`'s and `Return`'s expressions, `StatementExpression`, a resource's expression, `Thrown`, `Simple::Assert`, a switch's selector and yield values, an annotation's element values, a field's initializer), so nothing typed inside an expression can be reached from the typed tree: the declarations and statements of a lambda body, an anonymous class body or a switch expression only exist as `Tree`. The gjf visitor over the typed tree (tasks 168a4 and 168b) needs them typed. This task keeps the typed expression (`Assigned` and the types under it) in those fields, and the projection into `Tree` moves to where `From<&Unit> for Node` projects the whole tree.

## Done when
- No typed construct holds a projected `Tree`, and the parser's small tests read the same trees
- Every fixture and the dev corpus pass
