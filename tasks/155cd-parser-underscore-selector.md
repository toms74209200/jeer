# Reject `_` after a selector and as a wildcard bound as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's ident() reports `_` where a name is required as `underscore not allowed here`, at the `_`. Task 155cb rejects it as a type-name segment (`class_type`'s `type_name`) and as an expression primary. jeer still takes `_` after `.` or `::` in an expression and as a wildcard bound. Found in task 155cb's review, oracle against jeer (every oracle message is `L1 ... underscore not allowed here`):
- `x = a._;` (field select): jeer formats it
- `x = a::_;` (method reference): jeer formats it
- `x = (a._) b;` (qualified cast): jeer gives `1:31: Punct(Semicolon) expected`
- `List<? extends _> x;` (wildcard bound): jeer gives `1:37: illegal start of expression`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
