# Accept an array initializer as the value of a resource

Bounded context: `parser`. Prerequisite: none.

javac reads the value of a resource as it reads the value of any variable: an expression or an array initializer. jeer reads an expression alone there, so it refuses the brace. Measured at 37b3b7f40 in the profile gjf. The profile unused-imports accepts every row in the oracle, and jeer reports there what it reports here:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { try (A x [] = { }) { } } }` | accepted | 1:36 illegal start of expression |
| `class A { void f() { try (A [] x = { }) { } } }` | accepted | 1:36 illegal start of expression |
| `class A { void f() { try (A x = { }) { } } }` | accepted | 1:33 illegal start of expression |
| `class A { void f() { try (var x = { }) { } } }` | accepted | 1:35 illegal start of expression |
| `class A { void f() { try (final A [] x = { }) { } } }` | accepted | 1:42 illegal start of expression |
| `class A { void f() { try (A [] x = { }; ) { } } }` | accepted | 1:36 illegal start of expression |
| `class A { void f() { try (A [] x = { 1, 2 }; B y = z) { } } }` | accepted | 1:36 illegal start of expression |
| `class A { void f() { try (A x @D [] = { }) { } } }` | 1:27 com.google.common.base.VerifyException (...) | 1:39 illegal start of expression |

## Done when
- Every row is written or reported as the oracle does, pinned by small tests, with an oracle fixture
- No other resource changes its output
- The dev corpus still matches every file, and every fixture passes
