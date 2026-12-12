# Visit the typed tree without its nodes

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). After tasks 168b14a to 168b14g and 168b14i.

After those tasks no typed visit reads its own `Node`: each still takes one only to find its children's nodes and hand them on, through `NODE`, `typed_links`, `typed_indices`, `Argued::Typed`, `Indexed::Typed` and the other pairs of a type with its node, and `compilation_unit` takes the significant tree of `Node::from(unit)`. As the typed visits call each other in a cycle (an expression reaches a class body, a lambda block or a switch body, and a type reaches an annotation's element values), no visit can drop its node before the rest, so this task removes the threading from every visit at once; it removes code and adds none.

## Done when
- Every typed visit takes only its construct's type, and no visit receives or walks a `Node`
- `compilation_unit` takes only the typed unit, `significant` serves only the reflow, and the visitor calls the projection no more (cleanups and reflow do until task 168c)
- The white-box tests in `src/gjf.rs` that build a visit's node with `Node::from` call the visit with its type alone
- Every fixture and the dev corpus pass
