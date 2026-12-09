# Keep a compact constructor's type parameters

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). After task 168aa2, which reads a constructor-shaped member with annotations after its type parameters, and projects those annotations after the `TypeParameters` node. Found by task 168aa2's check of the record forms on the oracle.

In a record body, javac reads `Ident {` after optional type parameters and annotations as a constructor with COMPACT_RECORD_CONSTRUCTOR, whatever the name (JavacParser.java 4805-4818): the annotations after the type parameters are appended to the modifiers (4783-4788), a name other than the record's only logs InvalidMethDeclRetTypeReq, which GJF ignores, and a name equal to the record's with annotations after the type parameters gives `illegal start of type` at the first of them (4809-4810). The type parameters are kept, `methodDeclaratorRest(pos, mods, null, names.init, typarams, ...)`. jeer's `Member::Compact` has no type parameters, so `declared` in `src/parser/declarations.rs` drops them from the tree (`Head::Compact`), and it rejects every form with annotations after the type parameters with `illegal start of type`, whatever the name.

The oracle (`scripts/oracle.sh gjf`) on JDK 25, with jeer's result today:

| source | oracle | jeer today |
| --- | --- | --- |
| `record R() {\n  <T> R {}\n}` | formats, unchanged | L2 `expected token: '<'; generated R instead` |
| `record R() {\n  <T> B {}\n}` | formats, unchanged | L2 `expected token: '<'; generated B instead` |
| `record R() {\n  <T> @Q B {}\n}` | L2 `expected token: 'Q'; generated { instead` | L2 `illegal start of type` |
| `record R() {\n  <T> @Q R {}\n}` | L2 `illegal start of type` | L2 `illegal start of type`, right |

The parser's part is to keep what javac keeps; printing the type parameters is GJF's visitMethod, task 168aa5 (`gjf`), which reads the field this task adds. `Member::Compact` is read in gjf only as `Member::Compact { name, block, .. }` (`src/gjf/visitor/declarations.rs`), so adding a field breaks no gjf site; the `CompactConstructorDecl` node gets a `TypeParameters` node, which gjf's `typed_compact` does not read yet, so the oracle's output for these forms is still a token check rejection after this task.

## Done when
- `parse` reads `<T> R {}`, `<T> B {}` and `<T> @Q B {}` in a record body as `Member::Compact` with their type parameters, the annotations after them appended to its modifiers after the leading ones, projected as `TypeParameters` after the `Modifiers` node and the appended annotations after it, outside the `Modifiers` node, with a small test of each tree
- `<T> @Q R {}` in `record R` keeps `illegal start of type` at the `@`
- Every fixture and the dev corpus pass
