# Report the end of the file behind an unfinished definition

Bounded context: `parser`. Prerequisite: 217z27.

A file that ends behind the first word of a top level definition is reported as a wrong definition instead of as ended. Every file is in this state while its first word, or the first word behind an import, is being typed.

| source | oracle | jeer |
| --- | --- | --- |
| `c` | 1:1 reached end of file while parsing | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `import a.B;\npub` | 2:1 reached end of file while parsing | 2:1 class, interface, annotation type, enum, record, method or field expected |
| `class A { } i` | 1:13 reached end of file while parsing | 1:13 class, interface, annotation type, enum, record, method or field expected |
| `package a; i` | 1:12 reached end of file while parsing | 1:12 class, interface, enum, or record expected |
| `class A { } }` | 1:13 class, interface, annotation type, enum, record, method or field expected | the same |
| `int x` | 1:1 class, interface, annotation type, enum, record, method or field expected | the same |
| `class A { } A<B> x` | 1:13 class, interface, annotation type, enum, record, method or field expected | the same |

A `\n` stands for a line break.

`JavacParser.reportSyntaxError` (JDK 25) gives "reached end of file while parsing" whenever the current token is the end of the file, at whatever place it reports. `Scan::diagnose` in `src/parser/grammar.rs` does the same for the token at `Proposition::at`, and `Rule` gives the place. So `at` has to be the token javac's parser stands at, and the place an earlier one. The refusals of `definition` in `src/parser/compilation_unit.rs` keep `at` on the definition. How far javac has read there is decided in the last branch of `classOrRecordOrInterfaceOrEnumDeclaration`: read it first.

Measured on every prefix of every fixture input (134,030 sources, profile gjf), at the head of 217z27. 1,213 differ this way, with "class, interface, annotation type, enum, record, method or field expected" (1,032) or "class, interface, enum, or record expected" (181). It is the largest class.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- None of the 1,213 prefixes is left, or each kind left is named with the reason
- No prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
