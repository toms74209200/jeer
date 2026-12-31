# End a literal behind the annotations that javac read after it

Bounded context: `parser`. Prerequisite: 217z47f, since the message of a mismatched token may now hold several lines. Both refuse every source of the tables with the profile gjf; only the message differs. The profile unused-imports accepts the sources of the first table in both and must not change.

javac keeps the annotations that no `[` follows inside the type of a parameter in `typeAnnotationsPushedBack`. They are in no tree, but they move the end of the expression before them: `term3Rest` reads the annotations, finds no selector behind them and ends with `return toP(t)`, which stores the end of the last token it read as the end of `t`. If `t` is still the literal, the literal ends behind the annotations. google-java-format takes the text of a literal from its start to its end (`visitLiteral`, `getSourceForNode`) and generates it as one token, which the next token of the input does not equal. jeer ends the literal at its own token and reports the `@` behind it:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f(int @X("s" @C .length()) [] ... c) { } }` | 1:25 expected token: '"s"'; generated "s" @C .length instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X("s" @C) [] ... c) { } }` | 1:25 expected token: '"s"'; generated "s" @C instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X(1 @C) [] ... c) { } }` | 1:25 expected token: '1'; generated 1 @C instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X(null @C) [] ... c) { } }` | 1:25 expected token: 'null'; generated null @C instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X(true @C) [] ... c) { } }` | 1:25 expected token: 'true'; generated true @C instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X('c' @C) [] ... c) { } }` | 1:25 expected token: ''c''; generated 'c' @C instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int[] @X("s" @a.D) ... p) { } }` | 1:27 expected token: '"s"'; generated "s" @a.D instead | 1:27 expected token: '@'; generated ) instead |
| `class A { void f(int @X(1.5f @B) [] ... c) { } }` | 1:25 expected token: '1.5f'; generated 1.5f @B instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X(1L @B @C(2)) [] ... c) { } }` | 1:25 expected token: '1L'; generated 1L @B @C(2) instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X("s" @B() ) ... c) { } }` | 1:25 expected token: '"s"'; generated "s" @B() instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X(1 /* a */ @B /* b */ (1)) [] ... c) { } }` | 1:25 expected token: '1'; generated 1 /* a */ @B /* b */ (1) instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X("s"\n@B) ... c) { } }` | 1:25 expected token: '"s"'; generated "s" (...) | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X(-1 @B) [] ... c) { } }` | 1:25 expected token: '1'; generated 1 @B instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X(- 1L @B) [] ... c) { } }` | 1:25 expected token: '1L'; generated 1L @B instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X(-/* c */1 @B) [] ... c) { } }` | 1:25 expected token: '1'; generated /* c */1 @B instead | 1:25 expected token: '1'; generated /* c */1 instead |
| `class A { void f(int @X(-1.0 @B) [] ... c) { } }` | 1:26 expected token: '1.0'; generated 1.0 @B instead | 1:26 expected token: '@'; generated ) instead |
| `class A { void f(int @X(+1 @B) [] ... c) { } }` | 1:26 expected token: '1'; generated 1 @B instead | 1:26 expected token: '@'; generated ) instead |
| `class A { void f(int @X(~1 @B) [] ... c) { } }` | 1:26 expected token: '1'; generated 1 @B instead | 1:26 expected token: '@'; generated ) instead |
| `class A { void f(int @X(- -1 @B) [] ... c) { } }` | 1:27 expected token: '1'; generated 1 @B instead | 1:27 expected token: '@'; generated ) instead |
| `class A { void f(int @X((int) -1 @B) [] ... c) { } }` | 1:31 expected token: '1'; generated 1 @B instead | 1:31 expected token: '@'; generated ) instead |
| `class A { void f(int @X((1 @B)) [] ... c) { } }` | 1:26 expected token: '1'; generated 1 @B instead | 1:26 expected token: '@'; generated ) instead |
| `class A { void f(int @X(f(1 @B, 2)) [] ... c) { } }` | 1:27 expected token: '1'; generated 1 @B instead | 1:27 expected token: '@'; generated , instead |
| `class A { void f(int @X({1 @B, 2 @C}) [] ... c) { } }` | 1:26 expected token: '1'; generated 1 @B instead | 1:26 expected token: '@'; generated , instead |
| `class A { void f(int @X(new int[1 @B]) ... c) { } }` | 1:33 expected token: '1'; generated 1 @B instead | 1:33 expected token: '@'; generated ] instead |
| `class A { void f(int @X(a ? 1 @B : 2) [] ... c) { } }` | 1:29 expected token: '1'; generated 1 @B instead | 1:29 expected token: '@'; generated : instead |
| `class A { void f(int @X("a" + "b" @B + "c") [] ... c) { } }` | 1:31 expected token: '"b"'; generated "b" @B instead | 1:31 expected token: '@'; generated + instead |
| `class A { void f(int @X(() -> 1 @B) [] ... c) { } }` | 1:31 expected token: '1'; generated 1 @B instead | 1:31 expected token: '@'; generated ) instead |
| `class A { void f(int @X(switch (1) { case -1 @B -> 2; }) ... c) { } }` | 1:43 expected token: '1'; generated 1 @B instead | 1:43 expected token: '@'; generated - instead |
| `class A { Object o = (int @X(1 @B) [] ... c) -> 1; }` | 1:30 expected token: '1'; generated 1 @B instead | 1:30 expected token: '@'; generated ) instead |

A backslash with an n stands for a line feed. The rule is the same for every kind of literal but a text block (see below) and behind every operator: a minus sign before a decimal integer belongs to the literal, and google-java-format writes it as a token of its own; every other prefix operator, a cast, parentheses and a call hold the literal inside them. Empty parentheses of an annotation that the ellipsis takes are gone before the text is compared, since the cleanups remove them; the parentheses of one that is in no tree stay, as in the row with `@B() )`.

A selector or a postfix operator behind the annotations makes a new tree, so the literal keeps its own end. An expression that is no literal is written from its parts. These rows are right already and have to stay so:

| source | oracle and jeer |
| --- | --- |
| `class A { void f(int @X(this @C) [] ... c) { } }` | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X((1) @B) [] ... c) { } }` | 1:26 expected token: '@'; generated ) instead |
| `class A { void f(int @X(int.class @B) [] ... c) { } }` | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X(A.this @B) [] ... c) { } }` | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X(super.a @B) [] ... c) { } }` | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X("s".length() @B) ... c) { } }` | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X("s"[0] @B) ... c) { } }` | 1:29 expected token: '@'; generated ) instead |
| `class A { void f(int @X(1 @B ++) [] ... c) { } }` | 1:25 expected token: '@'; generated + instead |
| `class A { void f(int @X("s" @B() .a) ... c) { } }` | 1:25 expected token: '@'; generated . instead |
| `class A { void f(int @X("s" @B() [0]) ... c) { } }` | 1:25 expected token: '@'; generated [ instead |
| `class A { void f(int @X("s" @B() ::a) ... c) { } }` | 1:25 expected token: '@'; generated : instead |
| `class A { void f(int @Z("s" @X) [] @B [] ... c) { } }` | 1:29 did not generate token "@" |
| `class A { void f(int @X("s" @a.D) p) { } }` | 1:22 illegal start of type |

Measured with the profile gjf at the head of 217z47c. Of 6,000 generated sources with such annotations 491 still differ, all of them in the message of a literal; 74 of them are text blocks, which this task leaves.

## Left: text blocks
A text block before such annotations still differs in its message behind this task, for example:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f(int @X("""\n  s\n  """ @B) ... c) { } }` | 1:25 expected token: '""" (...) | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X("""\n  s\n  """\n @B) ... c) { } }` | 1:25 java.lang.StringIndexOutOfBoundsException: Range [0, -1) out of bounds for length 2 (...) | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X("""\n  s\n  """\n @\nB) ... c) { } }` | 1:25 java.lang.StringIndexOutOfBoundsException: Range [0, -2) out of bounds for length 1 (...) | 1:25 expected token: '@'; generated ) instead |

Both refuse every one of these sources. google-java-format takes the last line of the text without its last three characters, whatever they are, and crashes if the line has fewer. gjf would have to write that crash before any source reaches it, for no source that is accepted.

## Design
- The lexeme of a literal ends where javac's tree ends it: when `RestSelectors` reads annotations but no selector, and no `++` or `--` follows, the token of the literal gets the end of the last lexeme read. That goes for `Head::Literal` and for the number of `Head::Negative`
- The end of a text block is not moved: gjf takes its last line to end with the delimiter and cuts it there, so a later end would crash it. The token of a text block keeps the end it has
- gjf reads the literal from the start to the end of its token already, so nothing changes there
- gjf cuts the message of a mismatched token at its first line since 217z47f, which the row with a line feed needs
- The position of the lexeme among the tokens does not change, so the tree of the profile cst-roundtrip has to keep every token as it is

## Done when
- Every row of the first table is reported as the oracle does, pinned by small tests, with an oracle fixture
- Every row of the second table stays as it is
- No generated source that agrees with the oracle today differs, with the profiles gjf and unused-imports
- No nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
