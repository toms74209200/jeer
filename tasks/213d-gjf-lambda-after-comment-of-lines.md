# Keep a comment of several lines with the lambda that follows it

Bounded context: `gjf` (`src/gjf/visitor/lambdas.rs`).

A block comment of several lines before a lambda with one parameter without parentheses is laid out in another way than GJF does it:

```java
class A {
  void f() {
    f(/* a
       b */ x -> { g(); });
  }
}
```

GJF writes `f(/* a`, the comment's second line as it is in the input, `b */ x -> {`, and the body at the indent of a statement in `f`. jeer breaks after `f(`, moves the second line under the first, and indents the body by eight more.

The solver is not the cause (`Doc::Comment` in `src/gjf/doc.rs` ends the first line of a trial as `LayoutSolver.leaf` does). The two solvers are given different trees. `LayoutBuilder.firstOpenBefore` puts the comments before a token in front of the levels opened right before it, and stops at the first event that is not an open. GJF visits the parameter as a variable (`visitLambdaExpression`, `visitVariables`, `declareOne`), and `declareOne` opens and closes an empty level, for the type that is not there, before the name. So the comment stays inside the lambda's levels, in a group with `x -> {` that counts only the comment's first line, fits on the line and is appended as it is. `Visitor::typed_lambda` opens one level for `Parameters::Single` and writes the name at once, so `Builder` moves the comment out in front of the arguments. There it is a leaf of the trial, which ends at the comment's first line, before the end of the prefix, and the fallback is taken.

Measured at 4cb5aaa1 with the oracle:

- jeer differs for a comment of two or three lines, one whose lines start with `*`, one whose last line is too long, and one followed by a second comment; for a lambda alone in the arguments, first of two, in a constructor call, in a nested call and in a chain; for `(x) -> { ... }`, whose parentheses the cleanup removes; for `_`; and for an expression body that does not fit on the line. With two arguments both break after `f(`, and only the comment's second line differs
- jeer agrees for a block comment of one line, a line comment, a javadoc comment, a method reference, a text block, an anonymous class, a lambda whose parameters stay in parentheses (`(x, y)`, `(int x)`, `()`), a lambda as the second argument, and a comment before the arrow or the body
- With an empty level opened and closed before the name in the arm of `Parameters::Single`, jeer agrees on all 47 of these inputs

## Done when
- jeer gives the oracle's output for the source above
- Oracle fixtures of our own in the gjf table cover a comment of several lines before a lambda with a block body alone in the arguments, before one that is the first of two arguments, and before one with an expression body that does not fit on the line; a fixture that agrees today covers the same comment before `(x, y) -> { ... }`, where GJF breaks after the parenthesis
- The dev corpus still matches every file
