# Hold a switch expression in the tree where a type stands

Bounded context: `parser`. A refactoring: no answer changes. Prerequisite: none. 217z3c and 217z3d follow.

javac's rule (`JavacParser` of JDK 25): `case SWITCH` of `term3` does not ask the mode and returns its switch expression without `term3Rest`. So every caller that reads a type through `term3` (`parseType`, `unannotatedType`, `typeArgument`, the pattern of `instanceof`) gets the switch expression as the type, with nothing behind it: no dimensions, no dot, no type arguments, no `::`. The case of a lambda returns the same way (217z78), so one alternative for an expression serves both.

Today `Untyped` in `src/parser/types.rs` reads the switch expression for its errors and then refuses the type at its start, because no tree can hold it.

## Which fields have to hold it

The result of `term3` in the type mode is a `TypeOrVoid` in jeer, and these hold one (measured at 202b03ff0):

- `Field::ty`, `Returns::Value`, `LocalVariable::ty`, `Superclass::ty`, `Clause<TypeOrVoid>`, `Bound::first` and `rest`, `Component::ty`, `Parameter::Formal::ty` and `Receiver::ty`, `Explicit::declared` of a lambda, `Catch::first` and `rest`, `ArgumentType::ty` (casts, patterns, type arguments, wildcard bounds), `TestedType::Void` (the target of `instanceof`)

`Field::ty` and `Returns::Value` hold an `ArgumentType` since 217z22c. Both need the expression: the oracle formats `switch (a) { } x;` and `switch (a) { } f() { }` at the top level of a file and `class A { <T> switch (a) { } f() { } }`. In a class body a field has no such type (`class A { <T> switch (a) { } x; }` is refused with "'(' expected")

So one alternative beside `Void` and `Type` reaches every place. A void type ends the term in the same way (`case VOID` returns without `term3Rest`), and `ArgumentType` and `TestedType::Void` already hold a void type with an empty `TypeRest`.

## What stands in the way

`src/gjf` matches `TypeOrVoid` in full in `walk.rs` and `visitor/declared.rs`, and `BaseKind` in `walk.rs`, `visitor/types.rs` and `visitor/ends.rs`, so a new variant of either changes two bounded contexts at once. 217z65c solved the same for `DimensionsOrQualifier` with a `Deref` to the old type, which 217z65e removed when `src/gjf` matched on it. A `Deref` needs a value of the old type for the new alternative, and a switch expression has no `Type`.

One way that compiles `src/gjf` unchanged: the `keyword` of `TypeOrVoid::Void` becomes a sum of the `void` keyword and a boxed expression (`Operand`), which derefs to its first lexeme. The parser builds the value and refuses it as before; 217z3c makes `src/gjf` match on it; 217z3d accepts it and drops the `Deref`. Look for a better one first: the name `Void` then covers an expression, and no context may rename it alone.

## Shared with 217z22d, 217z22e, 217z3c, 217z3d and 217z78

A switch expression and a lambda stand where javac reads a type as well (`case SWITCH` and the lambda of `term3` return in any mode). An expression beside `Void` and `Type` in `TypeOrVoid` reaches every field that holds a `TypeOrVoid` at once. So

- 217z22d and 217z22e widen `LocalVariable`, `Catch`, `Superclass`, `Clause` and `Bound` to a type with its `TypeRest` by keeping its `TypeOrVoid` (as `ArgumentType`, `Parameter::Formal`, `Component`, `Field` and `Returns::Value` do), not by a type of its own
- `src/gjf` reads all of them through `DeclaredType`, so 217z3c can add the expression in that one place
- `ArgumentType` takes 256 bytes. `Returns` holds it beside variants of 56 bytes, and clippy refuses a difference over 200, so it must not grow

## Stack

The type grammar and the expression grammar are one cycle of calls. A call from `Untyped` to `Primary` or to `SWITCH_EXPRESSION` made LLVM inline the whole parser in another order: 57 of 228 nesting shapes got up to 12% less deep (`while` 539 to 471 levels at a stack of 2 MB), with `#[inline(never)]` or `#[cold]` on `Untyped` as well. `Unary` is on the way to every type already, so `Untyped` calls it, and it asks the kind of the token itself: with `SWITCH.run` the frame of `TypeTerm` was 32 bytes larger and ten shapes lost a level, with `Peek(SWITCH)` and `and_then` 112 bytes. Compare the frames of every function and the depth of every shape again when that call moves or its result is kept.

## Done when
- The parser builds the tree of a switch expression read as a type and refuses it where `Untyped` refuses it today, with the same message, line and column
- `src/gjf` compiles unchanged, and no generated source and no fixture text changes its answer in any profile
- `TypeOrVoid`, `ArgumentType` and `TestedType` are no larger, no nesting shape takes more stack, and ordinary sources are parsed no more slowly
- The dev corpus still matches every file, and every fixture passes
