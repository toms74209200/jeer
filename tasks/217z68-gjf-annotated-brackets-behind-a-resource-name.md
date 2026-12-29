# Refuse annotated brackets behind the name of a resource

Bounded context: `gjf`. Prerequisite: none.

google-java-format writes the variable of a resource with its whole type: it does not take the dimensions from the type first, as it does for a local variable. The visit of the array type writes the dimensions that stand in front of the name, then verifies that none is left. An annotated dimension behind the name is still there, so the visit throws. jeer writes the source. Measured with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { try (A x @D [] = y) { } } }` | 1:27 com.google.common.base.VerifyException (...) | accepted |
| `class A { void f() { try (final A x @D [] = y) { } } }` | 1:33 com.google.common.base.VerifyException (...) | accepted |
| `class A { void f() { try (A @B [] x @D [] = y) { } } }` | 1:30 com.google.common.base.VerifyException (...) | accepted |
| `class A { void f() { try (A x [] @D [] = y) { } } }` | 1:27 com.google.common.base.VerifyException (...) | accepted |
| `class A { void f() { try (A x @D [] [] = y) { } } }` | 1:27 com.google.common.base.VerifyException (...) | accepted |
| `class A { void f() { try (A x @D [] = y; A z = y) { } } }` | 1:27 com.google.common.base.VerifyException (...) | accepted |

These are written as the oracle writes them:

| source | oracle |
| --- | --- |
| `class A { void f() { try (A x [] = y) { } } }` | accepted |
| `class A { void f() { try (A @B [] x = y) { } } }` | accepted |
| `class A { void f() { A x @D [] = y; } }` | accepted |
| `class A { void f() { for (A x @D [] : y) { } } }` | accepted |
| `class A { void f() { for (A x @D [] = y; ; ) { } } }` | accepted |
| `class A { void f() { try { } catch (A x @D []) { } } }` | accepted |

## Done when
- Every row is reported or written as the oracle does, pinned by small tests, with an oracle fixture
- No other resource or variable changes its output
- The dev corpus still matches every file, and every fixture passes
