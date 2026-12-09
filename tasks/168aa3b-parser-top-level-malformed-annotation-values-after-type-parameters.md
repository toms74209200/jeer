# Recover an annotation value's expression after a top-level method's type parameters

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). After task 168aa3, which ports the speculative parse's recovery of the annotations after a top-level method's type parameters but for an expression value that fails after consuming tokens. Found by task 168aa3.

javac's speculative parse (a VirtualParser running topLevelMethodOrFieldDeclaration, JavacParser.java parseCompilationUnit) reads an annotation's value with term1 (annotationFieldValue, annotationValue), and VirtualParser's syntaxError returns an Erroneous tree without consuming the token, so term1, term2 and term3 go on past the error: a prefix operator takes the Erroneous operand (`-)`), term2Rest reads a binary operator after an Erroneous term3 (`*x`), term1Rest reads a conditional's `:` after an Erroneous middle operand (`a ? : b`), ident() consumes `assert` after logging AssertAsIdentifier, and a primitive type's bracketsSuffix leaves the `)` after `'.class' expected` (`int)`). The method after the annotation is then still a METHODDEF. jeer's `RecoveredValue` in `src/parser/modifiers.rs` ports only the values term1 reads without error and the tokens where term1 consumes nothing (term3's default arm), and takes every other value with the strict `ElementValueGrammar`, so a value that fails after consuming tokens makes `speculated` return `None` and jeer reports `class, interface, annotation type, enum, record, method or field expected` at 0.

Porting this needs term1's recovery under VirtualParser, a recovering mode of jeer's expression grammar, not only `speculated`.

The oracle (`scripts/oracle.sh gjf`, line L1) and `javac -XDrawDiagnostics` (column) on JDK 25, with jeer's result today:

| source | javac's first error | oracle | jeer today |
| --- | --- | --- | --- |
| `<T> @A(-) int f() {}` | 1:9 `illegal start of expression` | L1 `illegal start of expression` | 1:1 generic |
| `<T> @A(*x) int f() {}` | 1:8 `illegal start of expression` | L1 `illegal start of expression` | 1:1 generic |
| `<T> @A(a ? : b) int f() {}` | 1:12 `illegal start of expression` | L1 `illegal start of expression` | 1:1 generic |
| `<T> @A(assert=1) int f() {}` | 1:8 `as of release 1.4, 'assert' is a keyword, ...` | L1 the same | 1:1 generic |
| `<T> @A(int) int f() {}` | 1:11 `'.class' expected` | L1 `'.class' expected` | 1:1 generic |

`<T> @A(1 + ]) int f() {}` stays generic: javac's recovery leaves `]`, where no type starts (its case is in `when_parse_with_a_top_level_then_returns_its_tree_or_javac_s_error`).

## Done when
- `speculated` reads an annotation value after a top-level method's type parameters with term1's recovery under VirtualParser, and `parse` reports javac's error at javac's position for each source above, with a case each in `when_parse_with_a_top_level_then_returns_its_tree_or_javac_s_error` (offsets 8, 7, 11, 7 and 10)
- `<T> @A(1 + ]) int f() {}` keeps its generic rejection at 0
- Every fixture and the dev corpus pass
