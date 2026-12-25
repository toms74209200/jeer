# Keep a comment before the `;` of a rule in the level of its statement

Bounded context: `gjf` (`typed_case` of `src/gjf/visitor/declarations.rs`).

For `class A { void f() { switch (a) { default -> f()`, a newline, `// d`, a newline and `; } } }`, the oracle breaks after the arrow and puts the comment and the `;` at the indentation of `f()`, while jeer keeps `f()` after the arrow and puts both at the indentation of `default`:

```java
      default ->
          f()
          // d
          ;
```

```java
      default -> f()
      // d
      ;
```

GJF's rule: in a `switch` statement javac makes the body of such a rule an expression statement. `visitCase` scans it inside the level that it opens with `plusFour`, and `visitExpressionStatement` writes the `;` before `visitCase` closes that level. So `OpsBuilder.build` puts the comment's forced break into the level: the level breaks after the arrow, and the comment takes its indentation. In a `switch` expression the body is the expression alone. `visitCase` closes the level and then writes the `;` with `guessToken`, so the comment is outside.

`typed_case` treats `RuleBody::Expression`, the body in a statement, as `RuleBody::Value`, the body in an expression: it adds the `CLOSE` before the `;` for both. Its arm for `RuleBody::Throw` has the `;` inside, as GJF does.

Measured at master a85e3fc0, with each body in `class A { void f() { switch (a) { ... } } }`, or in `class A { int x = switch (a) { ... }; }` for a `switch` expression, and `#` for the comment:

| source | jeer |
| --- | --- |
| `default -> f()#;`, `case 1 -> f()#;`, `case 1 -> f()#; default -> g();` | differs |
| `case 1 -> x = 1#;`, `case 1 -> x++#;`, `case 1 -> new B()#;` | differs |
| `default -> x = switch (b) { default -> 1; }#;` | differs |
| `default -> throw x#;`, `default -> { f()#; }` | agrees |
| `default: f()#;`, `default: throw x#;` | agrees |
| in a `switch` expression: `default -> 1#;`, `case 1 -> f()#; default -> 2;`, `default -> throw x#;`, `default -> { yield 1#; }`, `default: yield 1#;` | agrees |
| without a `switch`: `f()#;`, `throw x#;`, `return 1#;` | agrees |

A row that differs does so for each of these comments: `// d` on a line of its own, `// d` on the line of the body, `/* d */` after a newline, with a newline after it or not, a block comment of two lines, `/** d */` on a line of its own or on the line of the body, two line comments, and `// d` with a blank line before it, after it or on both sides. The blank lines stay in both outputs. Every row agrees for `/* d */` on the line of the body, which stays there, and without a comment, also at every width of the body around 100 columns.

## Done when
- Each row that differs gives the oracle's output with each of the comments above
- Oracle fixtures of our own in the gjf table cover a line comment, a block comment after a newline and a javadoc comment before the `;` of a rule in a `switch` statement, and a line comment before the `;` of a rule in a `switch` expression, and white-box tests check the levels of both arms
- The dev corpus still matches every file, and every fixture passes
