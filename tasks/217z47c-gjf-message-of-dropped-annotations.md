# Report the annotations that the oracle drops behind a literal or behind later dimensions as it does

Bounded context: `gjf`. Prerequisite: none. Both refuse every source of the tables; only the message and the place differ. The profile unused-imports accepts them in both.

javac keeps the annotations that no `[` follows inside the type of a parameter in `typeAnnotationsPushedBack`, and a `...` of the parameter takes the last ones. The others are in no tree, so google-java-format stops at their `@` when it compares its output with the tokens. jeer reports `expected token: '@'; generated X instead` at the token before them, which is what the oracle does for most sources.

The oracle writes a literal and the annotations behind it as one token, and names both:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f(int @X("s" @C .length()) [] ... c) { } }` | 1:25 expected token: '"s"'; generated "s" @C .length instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X("s" @C) [] ... c) { } }` | 1:25 expected token: '"s"'; generated "s" @C instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X(1 @C) [] ... c) { } }` | 1:25 expected token: '1'; generated 1 @C instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X(null @C) [] ... c) { } }` | 1:25 expected token: 'null'; generated null @C instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X(true @C) [] ... c) { } }` | 1:25 expected token: 'true'; generated true @C instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X('c' @C) [] ... c) { } }` | 1:25 expected token: ''c''; generated 'c' @C instead | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(int @X(this @C) [] ... c) { } }` | 1:25 expected token: '@'; generated ) instead | the same |

With annotated dimensions behind a dimension that has none, the oracle reports the dropped annotations themselves:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f(int @Z(f() @X) [] @B [] ... c) { } }` | 1:29 did not generate token "@" | 1:25 expected token: '@'; generated ) instead |
| `class A { void f(D @Z(f() @X) @B [] @Z() [] ... c) { } }` | 1:27 did not generate token "@" | 1:23 expected token: '@'; generated ) instead |
| `class A { void f(D @Z(new Object() { int f @X; }) @B [] @Z() [] ... c) { } }` | 1:44 did not generate token "@" | 1:38 expected token: '@'; generated } instead |
| `class A { void f(int @Z(f() @X) @B [] ... c) { } }` | 1:25 expected token: '@'; generated ) instead | the same |
| `class A { void f(int @Z(f() @X) [] [] ... c) { } }` | 1:25 expected token: '@'; generated ) instead | the same |
| `class A { void f(A<int @X> [] @B [] ... c) { } }` | 1:20 expected token: '@'; generated > instead | the same |

Measured at the head of 217z47 with the profile gjf. Seen among 9,000 generated sources with annotations that no bracket follows inside the type of a parameter.

## Done when
- Every row is reported as the oracle does, pinned by small tests, with an oracle fixture
- No generated source that agrees with the oracle today differs
- The dev corpus still matches every file, and every fixture passes
