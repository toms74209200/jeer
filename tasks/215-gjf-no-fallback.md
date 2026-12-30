# Never return the input unchanged from the gjf step

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). Prerequisite: none.

`gjf::step` returns the input unchanged whenever formatting yields `Unformatted::Deferred` (`settle`, `src/gjf.rs`). One site is left: `token` (`src/gjf/visitor.rs`) for a trivia or end-of-file token kind. The package annotations are read as the module declaration's are, and a name in front of a method reference is written as any other name with fields, so neither defers any more.

## Measured

No input reaches the site. A binary that refuses there with a message of its own was run at 8dd2de6eb in the profiles gjf, gjf-reflow, gjf-trim and unused-imports on every fixture input (2,640), on every prefix of them (147,713), on the dev corpus (5,716) and on 5,400 generated sources (method references, package declarations, literals): no source gave that message.

Every `Lexeme` of the tree is made from a significant token (`Scanned::new`, `Input::current` and the split `>` of `Close` in `src/parser/`), but `token` takes a `lexer::token::Token`, whose kind also has the trivia kinds.

## What rules the arm out

A narrower kind in the lexer or the parser does not get there one context at a time:
- gjf matches the kind exhaustively, so the type of `Lexeme::token` cannot become narrower in the parser alone, and gjf cannot drop the arm before it does
- a narrow kind beside `token` makes every `Lexeme` larger and says the kind twice, in two fields that can disagree
- writing the trivia kinds with the literals' arm would be a default for a case that no test reaches

gjf can do it alone. The oracle has three writers, and each call site of its visitor knows which one it needs: `token` for a name or a keyword (javac's decoded name), `OpsBuilder.op` for punctuation (one token for each character) and `visitLiteral` for a literal (the source text, a text block told by its opening). jeer's `token` reads from the kind of the token what each of its 264 call sites knows from the place of the lexeme in the tree. When the call site says which of the three it writes, as one sum type that `token` matches, no token kind is matched any more.

A call site that writes lexemes of two kinds in one loop (the package name with its dots, for example) tells them apart where it builds the list. If the change is too large for one branch, slice it by the files of `src/gjf/visitor/`: the old writer stays beside the new one until the last file.

## Done when
- `token` matches no token kind; `Unformatted::Deferred`, `Refused::Deferred` and `settle` are gone with their tests
- A binary that checks the kind of each written token against what its call site says finds no difference on the fixtures, their prefixes, the dev corpus and generated sources with escapes in names, keywords, punctuation and literals; the call sites that none of them reaches are listed and read
- No answer of jeer changes that the oracle does not give: acceptance, message, line, column and output on the same sets
- Every fixture and the dev corpus pass
