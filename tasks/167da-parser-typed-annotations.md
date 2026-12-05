# Read annotations into typed nodes

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

`ANNOTATIONS` (`src/parser/types.rs`) reads each annotation through `Legacy(|parser| parser.annotation())`, which weaves it into a `Woven` node mid-read. Every type, dimension, member, select and pattern then holds its annotations as `Vec<Woven>` and finds an annotation's position from the `Woven`'s raw token index (`Earlier::Token(annotation.start)`). Cut from task 167d.

This task makes `ANNOTATIONS` read `AnnotationGrammar` (task 166a's typed `Annotation`). The holders keep typed annotations, the projection projects them, and positions come from the annotation's `@` lexeme (`Earlier::Lexeme`). `Parser::annotation` goes.

The small tests that run `Legacy(|parser| parser.annotation())` (in `src/parser/grammar.rs`, on `@A x` and `@;`) run `AnnotationGrammar` instead and still expect `<identifier> expected` at offset 1.

## Done when
- No grammar reads an annotation through `Legacy`, no node holds an annotation as `Woven`, and `Parser::annotation` is gone
- Every fixture and the dev corpus pass, as before
