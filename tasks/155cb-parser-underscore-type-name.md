# Reject `_` as a type name as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's ident() reports `_` where a name is required as `underscore not allowed here`, at the `_`, and Spotless prints that message. Task 155ca rejects it after `throws` and `new`, in `thrown_type` and `creator`. `ty()` and `class_type` after a `.` (`src/parser/types.rs`) still take `_` as a type name. Found in task 155ca's review, oracle against jeer (every oracle message is `underscore not allowed here`):
- `class A extends _ {}` (L1), `class A implements _ {}` (L1), `class A<T extends _> {}` (L1): jeer formats them
- a field `_ x;` (L2) and a parameter `void f(_ x)` (L2): jeer formats them
- in a method body: `_ x = null;`, `final _ x = null;`, `a instanceof _`, the cast `(_) a`, `List<_> x;`, `catch (_ e)` (all L3): jeer formats them
- `new a._()` (L3) against `3:14: Punct(LParen) expected`
- `throws a._` (L2) against `2:20: Punct(Semicolon) expected`
- `final _;` (L3) against `3:12: <identifier> expected`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser rejects `_` as a type name in one place, which also takes over the `underscore not allowed here` arms of `thrown_type` and `creator`
