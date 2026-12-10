# Drop the modifiers before an underscore pattern as javac does

Bounded context: `parser` (`src/parser/`). Split from task 168b8 (the case came from task 165ca), whose oracle check found it refused by the parser, not by GJF's visit.

javac's parsePattern (JavacParser 976-985) reads optFinal's modifiers, then on an underscore without a parsed type builds an AnyPattern and drops them, so `case R(final _) -> {}` passes javac's parser, and GJF's token check fails on the dropped `final` with `L4 google-java-format(google-java-format) error: expected token: 'final'; generated _ instead` (checked on the oracle; fixture reject-case-final-underscore-component). jeer's parser refuses it at the underscore with `underscore not allowed here` (4:20).

## Done when
- The parser accepts `final` (and the other modifiers optFinal reads) before an underscore record component, dropping them as parsePattern does, with a small test in the parser's pattern table
- Every fixture and the dev corpus pass
