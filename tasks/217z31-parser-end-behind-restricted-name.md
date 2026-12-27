# Report the end of the file behind a restricted type name

Bounded context: `parser`. Prerequisite: 217z27.

javac reads the whole type before it refuses `var`, `yield`, `record`, `sealed` or `permits` as its name, so a file that ends behind the type is reported as ended. jeer names the restricted word. A handler without its `try`, or an `else` without its `if`, is read as a whole in the same way.

| source | oracle | jeer |
| --- | --- | --- |
| `class A { var` | 1:11 reached end of file while parsing | 1:11 'var' is not allowed here |
| `class A { record` | 1:11 reached end of file while parsing | 1:11 'record' is not allowed here |
| `class A { sealed` | 1:11 reached end of file while parsing | 1:11 'sealed' is not allowed here |
| `class A { List<sealed` | 1:16 reached end of file while parsing | 1:16 'sealed' is not allowed here |
| `class A extends yield` | 1:17 reached end of file while parsing | 1:17 'yield' is not allowed here |
| `enum E implements permits` | 1:19 reached end of file while parsing | 1:19 'permits' is not allowed here |
| `record R(var` | 1:10 reached end of file while parsing | 1:10 'var' is not allowed here |
| `class A { void f() { x = o instanceof sealed` | 1:39 reached end of file while parsing | 1:39 'sealed' is not allowed here |
| `class A { void f() { var x[]` | 1:22 reached end of file while parsing | 1:22 'var' is not allowed as an element type of an array |
| `class A { void f() { var x, y` | 1:22 reached end of file while parsing | 1:22 'var' is not allowed in a compound declaration |
| `class A { void f() { catch (E e) { }` | 1:22 reached end of file while parsing | 1:22 'catch' without 'try' |
| `class A { void f() { finally { }` | 1:22 reached end of file while parsing | 1:22 'finally' without 'try' |
| `class A { void f() { else { }` | 1:22 reached end of file while parsing | 1:22 'else' without 'if' |
| `class A { void f(var x` | 1:18 'var' is not allowed here | the same |

`JavacParser.reportSyntaxError` (JDK 25) gives "reached end of file while parsing" whenever the current token is the end of the file, at whatever place it reports. `Scan::diagnose` in `src/parser/grammar.rs` does the same for the token at `Proposition::at`, and `Rule` gives the place. So `at` has to be the token javac's parser stands at, and the place an earlier one.

Measured on every prefix of every fixture input (134,030 sources, profile gjf), at the head of 217z27. 334 differ this way: `sealed` 91, `var` 152, `record` 42, `yield` 20, `permits` 17, and 4 each for `catch`, `finally` and `else`.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- None of the 334 prefixes is left, or each kind left is named with the reason
- No prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
