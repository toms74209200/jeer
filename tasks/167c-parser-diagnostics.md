# Report every syntax error as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Every rejected gjf fixture whose error is javac's gets javac's message at javac's line from the parser. Cut from task 167. These still differ, oracle against jeer:
- A type argument's type that stops at `.` or `[` (task 164c's review). javac reports the unfinished select or bracket, where jeer's type-argument list reports `> or ',' expected` or `> expected`:
  - `List<b.` then `> x;` gives `<identifier> expected` on line 3
  - `List<b[` then `> x;` gives `']' expected`
  - the same through `x = a.<b.` then `>c();` and `x = a<b.` then `>::m;`
  - fixtures: reject-type-argument-unfinished-select, reject-type-argument-unfinished-brackets, reject-call-type-argument-unfinished-select and reject-method-reference-type-argument-unfinished-select
- A top-level method whose type parameters javac recovers from (task 166b). javac's speculative topLevelMethodOrFieldDeclaration counts a method or field whose type parameters reported an error, so the real parse reports that error. jeer's top level fails the speculation and reports `class, interface, annotation type, enum, record, method or field expected`.
  - `<T void f() {}`, `<T` then `void f() {}` and `<T int f() {}` give `> expected`
  - `<T, > void f() {}` and `<> void f() {}` give `<identifier> expected`
  - fixtures: reject-top-level-method-unclosed-type-parameters, -after-newline and -int, reject-top-level-method-type-parameters-trailing-comma and reject-top-level-method-empty-type-parameters; reject-top-level-field-unclosed-type-parameters (`<T int x;`), which gives the declaration message in both already, keeps passing
- A compact constructor with a throws clause (task 166d). javac's constructorOrMethodOrFieldDeclaration reports `invalid compact constructor in record R (...)` at `throws` (`record R() { R throws E {} }`), where jeer reads `R` as a field's type and reports `<identifier> expected`. Fixture: reject-compact-constructor-throws.
- javac's illegal character message names the character: `illegal character: '#'` and `illegal character: '\ud83d\ude00'`, where jeer says `illegal character`. Fixtures: reject-illegal-character-ascii and reject-illegal-character-supplementary.

## Done when
- Every rejected gjf fixture whose error is javac's gets its `expected.error` message at its line from `parse`, judged by a small test over the fixtures
- Every fixture and the dev corpus pass
