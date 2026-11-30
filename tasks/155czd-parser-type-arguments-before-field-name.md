# Report a field name after a selector's type arguments as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's term3 identifier loop keeps a selector's type arguments for the next iteration (`// typeArgs saved for next loop iteration.`) and reports a following `.` and identifier with `if (token.kind == TokenKind.IDENTIFIER && typeArgs != null) return illegal();`. jeer does not report it and overflows its stack instead. Found in task 155czb, oracle against jeer:
- `x = a.<T>b.c;` in a method body: `L1 ... illegal start of expression` against jeer's `thread '<unknown>' has overflowed its stack`

## Done when
- Oracle fixtures, added in a fixtures task first, cover the case above across a newline and a comment (`reject-field-after-selector-type-arguments-after-newline`, `-after-comment`, skipped), lose their skip markers and pass
- The parser reports it with javac's message at javac's line, and never overflows its stack on it
