# Report this as a type name as javac's ident() does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's ident() reports `this` where a name is read and `this` is not allowed (allowThisIdent false) as `as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)`, at `this`. A type's names after a dot are such names, and so is a thrown type's first name, which javac reads through qualident. jeer's class_type_name goes on after a dot only for an identifier or `_` (and, since task 155cz, `assert` and `enum`), and thrown_type takes only those, so `this` there gives `<identifier> expected` before it. Found in the review of task 155cz, oracle against jeer:
- a field `a.` then `this x;` in a class body: `L3 ... as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)` against `2:4: <identifier> expected`
- `void f() throws` then `this {}` in a class body: `L3 ...` the same message, against `2:18: <identifier> expected`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
