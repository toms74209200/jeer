# Read literals as javac's literal() does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's literal() and term3's SUB case. Cut from task 167.
- A `-` before a decimal integer literal is read with it as one negative literal, comments between them included (task 163c's review). So `long x = - /*c*/ 3;` fails GJF's token check (`expected token: '3'; generated /*c*/ 3 instead`), where jeer formats it.
- literal()'s range errors, which jeer accepts (task 163aa's review). `2147483648` and `9223372036854775808L` give `integer number too large`, `1e999f` gives `floating-point number too large`, and `1e-999` gives `floating-point number too small`. `-2147483648` and `-9223372036854775808L` are accepted through the SUB case's literal(names.hyphen).

Fixtures: reject-negative-literal-after-comment, reject-integer-literal-too-large, reject-long-literal-too-large, reject-float-literal-too-large, reject-double-literal-too-small and negative-integer-literal-minimum.

## Done when
- The fixtures above pass with the oracle's message and line, their skip markers deleted, with small tests for the literals
- Every fixture and the dev corpus pass
