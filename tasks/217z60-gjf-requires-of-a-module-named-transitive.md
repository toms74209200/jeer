# Refuse a required module whose name starts with transitive

Bounded context: `gjf`. Prerequisite: none.

google-java-format writes the modifiers of a `requires` directive from the next tokens of the input: while the next token is `static` or `transitive` it writes that word. A module name that starts with `transitive` is written as a modifier too, and the name then fails at the token behind it. jeer writes the modifiers that the parser found, so it accepts such a directive. The profile unused-imports accepts all of these. Measured with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `module a { requires transitive; }` | 1:21 expected token: ';'; generated transitive instead | accepted |
| `module a { requires transitive.b; }` | 1:21 expected token: '.'; generated transitive instead | accepted |
| `module a { requires static transitive; }` | 1:28 expected token: ';'; generated transitive instead | accepted |
| `module a { requires transitive transitive; }` | 1:32 expected token: ';'; generated transitive instead | accepted |
| `module a { requires transitive static transitive; }` | 1:39 expected token: ';'; generated transitive instead | accepted |
| `module a { requires static transitive.b; }` | 1:28 expected token: '.'; generated transitive instead | accepted |

## Done when
- Every row is reported as the oracle does, pinned by small tests and a fixture
- `requires transitive b;`, `requires static transitive b;` and `requires transitive static b;` keep their output
- The dev corpus still matches every file, and every fixture passes
