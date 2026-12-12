# Sync expressions and types at their own first token

Bounded context: `gjf` (`src/gjf/visitor.rs`, `src/gjf/visitor/`). After task 168b14a.

Outside `declarations.rs`, the typed visits of annotations, element values, types, operands, selectors, operators, patterns, lambdas and array creations call `Visitor::sync` with the node they walk beside their type. `sync` syncs only at the node kinds in its list: a parenthesized expression, a method reference, an array creation or initializer and a record pattern are not synced, and the typed visit must keep that.

## Done when
- Every typed visit adds `Op::Sync` at the first token read from its construct's type, only where `sync`'s kind list syncs today; `operand_start` and `operation_start` are reused for expressions
- `Visitor::sync` and `sync_start` are removed
- Every fixture and the dev corpus pass
