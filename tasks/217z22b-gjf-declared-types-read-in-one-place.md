# Read every declared type in one place

Bounded context: `gjf`. A refactoring: no answer changes. Prerequisite: none. 217z22c to 217z22h and 217z3c follow.

The oracle formats `class A { int.x y; }`, while jeer rejects it. `Field`, `Returns`, `LocalVariable`, `Superclass`, `Clause`, `Bound` and `Catch` hold a `Type` or a `TypeOrVoid`, which cannot hold the names behind the dot. `src/gjf` names these two types in the readers of a field, a local variable, a resource, a return type and the clause of an enum, so the parser cannot widen a field alone.

`DeclaredType` in `src/gjf/visitor/declared.rs` stands for a type of every width, and parameters, components, patterns and casts are read through it. The other readers can do the same: what they ask is the first token, the annotations, the word `var`, the dimensions, and the type without them.

## Done when
- No reader of a declared type in `src/gjf` names `Type` or `TypeOrVoid`, its tests included, so that the parser can widen each field alone
- No code is added that no source reaches
- No source changes its answer in any profile, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
