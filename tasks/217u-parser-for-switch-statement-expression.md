# Read no selector after a switch expression

Bounded context: `parser` (`src/parser/operators.rs`).

The oracle rejects `class A { void f() { for (switch (a) { default -> f(); }.g(); ; switch (a) { default -> f(); }.g()) { } } }` with "not a statement", while jeer formats it. Neither the initializer nor the update of the `for` causes it: each alone shows the same difference, and so does every other place of an expression. `Primary` reads `REST` after a switch expression, and `Unary` reads its postfix operators after that, so jeer takes `switch (a) { ... }.g()` for a method call, which the check of a statement expression accepts.

javac's rule: `term3` returns a switch expression at its closing brace and does not go on to the selectors. No `.`, `[`, `::`, `++` or `--` belongs to it. A binary operator, `instanceof` and `?` still follow it, since those are read by the callers of `term3`. The body of a lambda is such an expression too, so what follows the brace there is a selector of the lambda itself.

Measured at master 44df16b4, each line as the only statement of `class A { void f() { ... } }`, with `S` for `switch (a) { default -> 1; }` (in a `for`: `default -> f();`):

| statement | oracle | jeer |
| --- | --- | --- |
| `for (S.g(); ; ) { }` | not a statement | formats |
| `for (; ; S.g()) { }` | not a statement | formats |
| `for (f(), S.g(); ; ) { }` | not a statement | formats |
| `for (S[0]++; ; ) { }` | not a statement | formats |
| `for (S.g = 1; ; ) { }` | not a statement | formats |
| `for (; ; S++) { }` | not a statement | formats |
| `x = S.g();` | ';' expected | formats |
| `x = S.g;` | ';' expected | formats |
| `x = S[0];` | ';' expected | formats |
| `x = S::g;` | ';' expected | formats |
| `x = S++;` | ';' expected | formats |
| `x = S.new B();` | ';' expected | formats |
| `x = (A) S.g();` | ';' expected | formats |
| `x = -S.g();` | ';' expected | formats |
| `int x = S.g();` | ';' expected | formats |
| `return S.g();` | ';' expected | formats |
| `x = b ? S.g() : c;` | : expected | formats |
| `f(S.g());` | ')' or ',' expected | formats |
| `x = switch (a) { default -> { yield S.g(); } };` | ';' expected | formats |
| `h(() -> S.g());` | formats, `.g()` on the lambda | formats otherwise |
| `h(() -> S[0]);`, `h(() -> S++);`, `h(() -> S::g);`, `h(b -> S.g());`, `x = () -> S.g();` | formats | formats otherwise |

Both agree on `x = S + 1;`, `x = S instanceof A;`, `x = S ? b : c;`, `(S).g();`, `for ((S).g(); ; ) { }`, `for (f(S); ; ) { }` and on the rejections of `S.g();`, `for (S; ; ) { }`, `for (S + 1; ; ) { }`, `for (S::g; ; ) { }`, `try (S.g()) { }`.

For `h(() -> switch (a) { default -> f(); }.g());` the oracle gives:

```java
    h(
        () ->
                switch (a) {
                  default -> f();
                }
            .g());
```

If the selectors of a lambda need a change in `gjf` as well, slice the task: the rejections first, in `parser` alone.

## Done when
- No selector and no postfix operator is read after a switch expression, and the selectors after a lambda whose body is one belong to the lambda
- Every statement of the table has an oracle fixture: the rejections with their messages, the lambdas with the oracle's output
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
