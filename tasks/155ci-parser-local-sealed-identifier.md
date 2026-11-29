# Reject `sealed` as a local name and before a local annotation type as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's blockStatement reports a local statement that starts with `sealed` in ways jeer does not. Task 155ce reports a sealed local class. Found in task 155ce and its review, oracle against jeer, each in a method body:
- `sealed x;` (a local of type `sealed`): `L3 ... 'sealed' is not allowed here` against jeer formatting it
- `sealed @interface B {}`: `L3 ... <identifier> expected` against jeer formatting it
- `sealed sealed class B {}`: `L3 ... 'sealed' is not allowed here` against `3:5: not a statement`
- `sealed non-sealed class B {}`: `L3 ... 'sealed' is not allowed here` against jeer formatting it

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
