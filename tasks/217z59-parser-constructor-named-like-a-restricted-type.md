# Refuse a constructor whose name is a restricted type name

Bounded context: `parser`. Prerequisite: none.

javac reads the name of a constructor as the type of a member first. It refuses `var`, `yield`, `record`, `sealed` and `permits` there before it looks at the parenthesis or the brace behind the name. jeer decides on the constructor from the token behind the name and never asks whether the name is a restricted one. The answer is the same in the profiles gjf and unused-imports, except where another one is given:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { var() { } }` | 1:11 'var' is not allowed here | accepted |
| `class A { yield() { } }` | 1:11 'yield' is not allowed here | accepted |
| `class A { record() { } }` | 1:11 'record' is not allowed here | accepted |
| `class A { sealed(int x) { } }` | 1:11 'sealed' is not allowed here | accepted |
| `class A { permits() { } }` | 1:11 'permits' is not allowed here | accepted |
| `class A { @X yield() { } }` | 1:14 'yield' is not allowed here | accepted |
| `class A { <T> @X var() { } }` | 1:18 'var' is not allowed here | accepted (gjf: 1:12 expected token: 'X'; generated ( instead) |
| `class A { Object o = new B() { var() { } }; }` | 1:32 'var' is not allowed here | accepted |
| `record R(int x) { var { } }` | 1:19 'var' is not allowed here | accepted |
| `record R(int x) { record throws T { } }` | 1:19 'record' is not allowed here | 1:26 invalid compact constructor in record R (...) |

These are read as the oracle reads them:

| source | oracle |
| --- | --- |
| `class A { module() { } }` | accepted |
| `var() { }` | accepted |
| `interface A { var(); }` | 1:15 'var' is not allowed here |
| `enum E { B; var() { } }` | 1:13 enum constant not expected here |

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated member with such a name and no prefix of one that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
