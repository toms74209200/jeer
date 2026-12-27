# Ask for a token behind the current one only where javac peeks

Bounded context: `parser`. Prerequisite: 217z27.

`parse` takes the parser's error in front of a bad token when `Scanned::asked` shows that the parser had not asked for a token behind the last one (217z25b). Five places ask for more tokens than javac (JDK 25) has read by then, so the lexer's error is reported instead of an earlier one of the parser. Today that is wrong for a few bad tokens. Task 217z26b makes two dots in a row a bad token as well, and without this task 307 of 30,000 generated sources rich in dots that agree today would differ.

| source | oracle | jeer |
| --- | --- | --- |
| `class A { } 1 #` | 1:13 class, interface, annotation type, enum, record, method or field expected | 1:15 illegal character: '#' |
| `class A { } void 1 #` | 1:13 class, interface, annotation type, enum, record, method or field expected | 1:20 illegal character: '#' |
| `class A { } A<B> 1 #` | 1:13 class, interface, annotation type, enum, record, method or field expected | 1:20 illegal character: '#' |
| `@A 1 #` | 1:4 class, interface, annotation type, enum, record, method or field expected | 1:6 illegal character: '#' |
| `enum E { 1 # }` | 1:10 enum constant expected here | 1:12 illegal character: '#' |
| `enum E { X; 1 # }` | 1:13 illegal start of type | 1:15 illegal character: '#' |
| `class A { Object v = (A & B c # }` | 1:24 ',', ')', or '[' expected | 1:31 illegal character: '#' |
| `class A { Object v = (A 1 # }` | 1:24 ')' expected | 1:27 illegal character: '#' |
| `class A { Object v = (A<B 1 # }` | 1:26 ')' expected | 1:29 illegal character: '#' |
| `class A { Object v = (A<B> c 1 # }` | 1:29 ')' expected | 1:32 illegal character: '#' |
| `class A { void f(Object o) { switch (o) { case R(static #` | 1:50 illegal start of expression | 1:57 illegal character: '#' |
| `class A { void f(Object o) { switch (o) { case R(static /*` | 1:50 illegal start of expression | 1:57 unclosed comment |

## Where jeer asks too early

Each of these matches on a tuple of token kinds, which reads every one of them before the first is known. javac reads the next one only when the one before it fits.

- `start` in `src/parser/compilation_unit.rs`: the second token of a definition matters behind `@` only
- `speculated` in the same file: the token behind a name, behind `void`, behind the name that follows `void`, and behind the name that follows a type
- `placement` in `src/parser/type_declarations.rs`: the token behind a name or `_` (`JavacParser.estimateEnumeratorOrMember`)
- `analyze` in `src/parser/case_labels.rs` (`JavacParser.analyzePattern`): two behind `(` only when a `)` is right behind it, and two behind `[` only when a `]` is
- `analyze` in `src/parser/parens.rs` (`JavacParser.analyzeParens`): behind `)` only when no type was seen; behind `(` only at the start; two behind a name only when a `)` is behind it; two behind `[` only when a `]` is behind it; behind the `>` that closes the last `<` only, then two behind it when a name follows, then three when a `)` follows that

## Measured

A prototype that asks in this order corrects 138 of 30,646 generated sources with a syntax error, a bad token or both, and none of them differs anew. In sources rich in dots it corrects 124 of 30,000, and 31 differ anew. All 31 have two dots in front of a malformed unicode escape, as `..\u12` or `enum E { ..\u12 }`: `lexer::read` returns the first dot, which javac has not read whole, and the parser now reports it. They agree today only because the parser asks for one token too many. Task 217z26b takes that dot away. The other order is worse: see there.

## Done when
- Every row above is reported as the oracle does, pinned by small tests, and each place asks only where javac peeks
- No generated source that agrees with the oracle today differs, but for two dots in front of a malformed unicode escape
- Accepted sources are not parsed more slowly, and a rejected long file stays linear
- The dev corpus still matches every file, and every fixture passes
