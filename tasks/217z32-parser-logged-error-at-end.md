# Keep an error javac logs itself at the end of the file

Bounded context: `parser`. Prerequisite: 217z27.

`JavacParser` (JDK 25) reports most errors through `reportSyntaxError`, which replaces the message by "reached end of file while parsing" when the current token is the end of the file. For some it calls `log.error` itself, and the message stays. `Scan::diagnose` in `src/parser/grammar.rs` knows this of `Message::ModifierNotAllowed` only (217z27).

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f(A this.t` | 1:26 wrong receiver parameter name | 1:26 reached end of file while parsing |
| `class A { void f(A a.b` | 1:23 wrong receiver parameter name | 1:23 reached end of file while parsing |
| `class A { void f(A ... this` | 1:28 varargs notation not allowed on receiver parameter | 1:28 reached end of file while parsing |
| `module a { provides b.C` | 1:24 'with' expected | 1:24 reached end of file while parsing |
| `class A { Object o = @A b.class` | 1:32 no annotations are allowed in the type of a class literal | 1:32 reached end of file while parsing |
| `class A { void f(A this[]` | 1:24 legacy array notation not allowed on receiver parameter | the same |

Not every message belongs to one of the two ways: "no annotations are allowed in the type of a class literal" is logged at one place of `JavacParser` and reported at another. Let the refusal say which way it goes where one message has both, and go through every call of `log.error` in `JavacParser`.

Measured on every prefix of every fixture input (134,030 sources, profile gjf), at the head of 217z27. 169 differ this way: the receiver's name 120, its varargs 6, `with` 22, the class literal 21.

## Done when
- Every row is reported as the oracle does, pinned by small tests, with a row for each message javac logs itself that the end of the file can follow
- None of the 169 prefixes is left, or each kind left is named with the reason
- No prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
