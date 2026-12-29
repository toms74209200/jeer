# Refuse brackets behind the name of a union catch parameter

Bounded context: `gjf`. Prerequisite: none.

javac wraps the union type of a catch parameter into an array type when brackets follow the name. google-java-format looks for a union type as the type of the parameter itself, finds an array type and descends into the union, where it throws. jeer writes the source. The profile unused-imports accepts all of these in both. Measured with the profile gjf at the head of 217z54b:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { try { } catch (E \| F b[]) { } } }` | 1:37 java.lang.IllegalStateException: expected manual descent into union types (...) | accepted |
| `class A { void f() { try { } catch (final E \| F b[][]) { } } }` | 1:37 java.lang.IllegalStateException: expected manual descent into union types (...) | accepted |
| `class A { void f() { try { } catch (E \| F b @X []) { } } }` | 1:37 java.lang.IllegalStateException: expected manual descent into union types (...) | accepted |
| `class A { void f() { try { } catch (E b[]) { } } }` | accepted | the same |
| `class A { void f() { try { } catch (E \| F b) { } } }` | accepted | the same |

## Done when
- Every row is reported or written as the oracle does, pinned by small tests, with an oracle fixture
- No other catch clause changes its output
- The dev corpus still matches every file, and every fixture passes
