# Report a late error in an annotation argument before a bad token behind it

Bounded context: `parser`. Prerequisite: none.

A late error in an annotation argument in front of a refused top level member, with a bad token behind it. `RecoveredArgument` in `src/parser/modifiers.rs` asks for the token behind any name to find the equals sign, where `ArgumentGrammar` does so behind an identifier alone, so the read counts as one that reached the bad token. The rows that the oracle answers with the bad token show the other side: jeer's recovered read ends before javac's does.

Measured at the head of 217z37a, profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `<T> @X(_ = 1) #` | 1:8 underscore not allowed here | 1:15 illegal character: '#' |
| `<T> @X(_ a #` | 1:8 underscore not allowed here | 1:12 illegal character: '#' |
| `<T> @X(yield(1) a #` | 1:8 invalid use of a restricted identifier 'yield' (...) | 1:19 illegal character: '#' |
| `<T> @X(o instanceof final R() #` | 1:31 illegal character: '#' | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> @X((int a.b) #` | 1:18 illegal character: '#' | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> @X(() -> { if (x) int y; #` | 1:30 illegal character: '#' | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> @X(() -> { switch (x) { case 1 -> ; #` | 1:41 illegal character: '#' | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<@A((var[] a) #` | 1:15 illegal character: '#' | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `Object o = (var[] a) -> 1; #` | 1:19 'var' is not allowed as an element type of an array | 1:28 illegal character: '#' |

Of 12,000 generated top level members 599 differ with a bad token behind them, most of them rows of 217z25c (an error of the member itself before the bad token); 16 of them have the definition message as jeer's answer.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column; every accepted source stays accepted and every refused one refused
- Accepted sources are not parsed more slowly, no nesting shape takes more stack, and a refused long file stays linear
- The dev corpus still matches every file, and every fixture passes
