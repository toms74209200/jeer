# Read a qualified name of a catch, record or lambda parameter

Bounded context: `parser`. Prerequisite: 217z65d.

`variableDeclaratorId` of `JavacParser` (JDK 25) returns a parameter with a qualified name without an error where `allowThisIdent` does not hold. While it holds, it refuses a name that is no receiver, so a catch parameter in an annotation of the first formal parameter may be `a.this`. jeer refuses every qualified name there. The tree holds the names in `DimensionsOrQualifier`, the projection writes them, and `src/gjf` reads them since 217z65d. What is left is to remove the refusal: `VariableName` and `CatchName` build the `Qualifier`, and refuse the source in place of returning it. A qualified name has no dimensions, so none are read behind it. `ExplicitParameter` and `ComponentGrammar` lie on the stack while an annotation of the parameter is read, and grow with each further `Explicit` or `Component` they hold. The first parameter of a lambda or a record header is another matter: javac takes it out of the list. It is 217z65g.

The oracle with unused-imports accepts every source but the marked ones, for which it reports the same as with gjf. jeer reports the same in both profiles:

| source | oracle, gjf | jeer |
| --- | --- | --- |
| `class A { void f(@X(() -> { try { } catch (E a.this) { } }) int c) { } }` | 1:44 expected token: 'a'; generated this instead | 1:52 ')' expected |
| `class A { void f(@X(() -> { try { } catch (E this.this) { } }) int c) { } }` | 1:44 expected token: '.'; generated ) instead | 1:55 ')' expected |
| `class A { void f() { try { } catch (E a.b) { } } }` | 1:37 expected token: 'a'; generated b instead | 1:42 ')' expected |
| `class A { void f() { try { } catch (final E a.b) { } } }` | 1:43 expected token: 'a'; generated b instead | 1:48 ')' expected |
| `class A { void f() { try { } catch (E \| F a.b) { } } }` | 1:41 expected token: 'a'; generated b instead | 1:46 ')' expected |
| `record A(int c, int a.b) { }` | 1:17 expected token: 'a'; generated b instead | 1:24 ',', ')', or '[' expected |
| `record A(int c, int... a.b) { }` | 1:17 expected token: 'a'; generated b instead | 1:27 ',', ')', or '[' expected |
| `class A { Object o = (int a, int a.b) -> 1; }` | 1:30 expected token: 'a'; generated b instead | 1:37 ',', ')', or '[' expected |
| `class A { Object o = (int c, var a.b) -> 1; }` (marked) | 1:22 invalid lambda parameter declaration (...) | 1:37 ',', ')', or '[' expected |
| `class A { void f() { try { } catch (E a.b[]) { } } }` (marked) | 1:42 ')' expected | the same |
| `record A(int c, int a.b[]) { }` (marked) | 1:24 ',', ')', or '[' expected | the same |

## Done when
- Every row is reported as the oracle does in both profiles, pinned by small tests, with oracle fixtures
- No source that the oracle refuses is accepted in the profile gjf
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
