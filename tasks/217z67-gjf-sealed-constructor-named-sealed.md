# Refuse a sealed member of an implicit class that is named sealed

Bounded context: `gjf`. Prerequisite: none.

javac takes `sealed` for a modifier when another `sealed` follows, so it reads `sealed sealed() { }` at the top level as a constructor named `sealed` with that modifier, and accepts it. google-java-format then takes both words for modifiers and does not find the name. jeer formats the source. The profile unused-imports accepts it in both. Measured with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `sealed sealed() { }` | 1:1 expected token: ')'; generated ( instead | accepted |
| `sealed sealed(int x) { }` | 1:1 expected token: 'int'; generated ( instead | accepted |
| `sealed sealed(A this) { }` | 1:1 expected token: 'A'; generated ( instead | accepted |
| `sealed sealed(A this, int y) { }` | 1:1 expected token: 'A'; generated ( instead | accepted |

These are read as the oracle reads them:

| source | oracle |
| --- | --- |
| `sealed() { }` | accepted |
| `public sealed() { }` | accepted |
| `static sealed(int x) { }` | accepted |
| `public int sealed() { }` | accepted |
| `sealed B() { }` | 1:1 'sealed' is not allowed here |
| `class A { sealed sealed() { } }` | 1:18 'sealed' is not allowed here |

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated member with modifiers that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
