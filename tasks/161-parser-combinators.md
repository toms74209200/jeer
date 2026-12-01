# Build the typed combinators and the top of a compilation unit

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

docs/design.md §8.5: the grammar is held as code, a deep embedding of typed combinators, one generic type per combinator (`Seq<A, B>`, `Alt<A, B>`, `Map<P, F>`, repetition, option, a token), each carrying its output type, interpreted by deep functions; choice commits once a token is consumed; a diagnostic is the proposition that failed and its position. This task builds that core and reads with it the part of a compilation unit with no ambiguity point of §8.2: the package declaration, imports (static and module imports) and a module declaration with its directives. It reads them in `parser::parse` itself: the new parser's result is projected into the tree `parse` returns today (`Node`, with the lexer's trivia placed by position), which gjf, steps and pipeline still read, and the first parser's procedures for these constructs are deleted in the same change, so the new code runs on every fixture and the dev corpus from its first commit and the first parser only shrinks.

Until task 167 the two parsers meet at one bridge, sized here: a combinator reads a nested construct a later task owns by calling the first parser's procedure for it at the same token position and taking its `Node`, and a first-parser procedure reads a construct already moved by calling its combinator and projecting the result. Each later task moves constructs across the bridge, and 167 removes it. This task also reads annotations (a package's and a module's), with an annotation's element values read across the bridge as expressions until task 163.

## Done when
- The combinators and their run interpreter exist with small tests over grammars of their own, including committed choice and both of javac's error positions (the end of the previous token, the current token)
- `parse` reads a compilation unit's package, imports and module declaration through the combinators into types of their own, projected into the current tree, and the first parser's procedures for them are gone
- Every fixture and the dev corpus pass as before
- Before the diagnostic type is fixed, docs/design.md §8.6's first question is answered on the oracle's rejected fixtures, whether javac's messages are a function of the failed proposition and the position, and the answer is recorded in §8.6 with the fixtures that settle it
