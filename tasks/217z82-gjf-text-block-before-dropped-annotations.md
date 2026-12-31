# Report a text block before dropped annotations as the oracle does

Bounded context: `gjf` first, then `parser`; slice the task, one branch for each. Prerequisite: none. Both refuse every one of these sources; only the message differs.

`LiteralTerm` in `src/parser/operators.rs` ends a literal behind the annotations that javac read after it, but leaves a text block at the end of its own token, because gjf takes its last line to end with the delimiter and cuts it there: a later end would crash it. A backslash with an n stands for a line feed. Measured with the profile gjf at the head of 217z47c:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f(int @X("""\n  s\n  """ @B) ... c) { } }` | 1:25 expected token: '""" (...) | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X("""\n  s\n  """\n @B) ... c) { } }` | 1:25 java.lang.StringIndexOutOfBoundsException: Range [0, -1) out of bounds for length 2 (...) | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X("""\n  s\n  """\n @\nB) ... c) { } }` | 1:25 java.lang.StringIndexOutOfBoundsException: Range [0, -2) out of bounds for length 1 (...) | 1:25 expected token: '@'; generated ) instead |

google-java-format takes the last line of the text without its last three UTF-16 units, whatever they are, and crashes if the line has fewer. gjf would have to write that crash before any source reaches it, and a branch that no source reaches is refused by the policy dead-code. So the two slices need a way in which each is reached on its own. Rare: 74 of 6,000 sources generated for such annotations. If no such way is found, leave the task and say so here.

## Done when
- Every row is reported as the oracle does, pinned by small tests, with an oracle fixture
- No generated source that agrees with the oracle today differs, with the profiles gjf and unused-imports
- The dev corpus still matches every file, and every fixture passes
