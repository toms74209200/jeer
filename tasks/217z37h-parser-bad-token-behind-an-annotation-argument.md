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

Of 12,000 generated top level members 599 differ with a bad token behind them, most of them errors of the member itself before the bad token (217z25d has corrected the ones javac logs, 217z37c to e have the others); 16 of them have the definition message as jeer's answer.

The recovered productions also pass over a name, a literal, a parameter list or a call that javac logs an error for, where the strict ones refuse it: `LAX_IDENTIFIER`, `RECOVERED_NAME` and `LITERAL` in `src/parser/modifiers.rs`, `RecoveredExplicitParameters` in `src/parser/lambdas.rs`. Where the strict parse of the member is not reached, the error is lost, or a later one is reported. Measured at the head of 217z25d, the same in the profile unused-imports:

| source | oracle | jeer |
| --- | --- | --- |
| `<T> @X(09) x;` | 1:9 illegal digit in an octal literal | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> @X((B) 09) x;` | 1:13 illegal digit in an octal literal | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> @X(_) x;` | 1:8 underscore not allowed here | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> @X(enum) x;` | 1:8 as of release 5, 'enum' is a keyword, and may not be used as an identifier | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> @X((int... a, int b) -> 1) x;` | 1:16 varargs parameter must be the last parameter | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> @X(yield(1)) int x;` | 1:8 invalid use of a restricted identifier 'yield' (...) | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> @X(09) #` | 1:9 illegal digit in an octal literal | 1:12 illegal character: '#' |
| `<T> @X(_) @X(() -> { 1; }) x;` | 1:8 underscore not allowed here | 1:22 not a statement |

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column; every accepted source stays accepted and every refused one refused
- Accepted sources are not parsed more slowly, no nesting shape takes more stack, and a refused long file stays linear
- The dev corpus still matches every file, and every fixture passes
