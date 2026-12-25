# Read a switch expression where javac reads a type

Bounded context: `parser`. If the layout of such a type needs a change in `gjf` as well, slice the task.

The oracle formats `class A { void f() { final switch (a) { } x = 1; } }`, while jeer rejects it with "illegal start of type".

javac's rule (`JavacParser` of JDK 25): `case SWITCH` of `term3` does not check the mode, unlike the other cases of an expression. So `parseType` returns a switch expression wherever its own caller reads a type through `term3`, and nothing before the attribution refuses it.

Measured at master 9ee47bbc, each as the only statement of `class A { void f() { ... } }`:

| statement | oracle | jeer |
| --- | --- | --- |
| `final switch (a) { } x = 1;` | formats | 1:28 illegal start of type |
| `@A switch (a) { } x;` | formats | 1:25 illegal start of type |
| `x = a instanceof switch (a) { };` | formats | 1:39 illegal start of type |
| `x = a instanceof switch (a) { } b;` | formats | 1:39 illegal start of type |
| `for (final switch (a) { } x : b) { }` | formats | 1:33 illegal start of type |
| `try (final switch (a) { } x = b) { }` | formats | 1:33 illegal start of type |
| `@A switch (a) { };` | 1:39 <identifier> expected | 1:25 illegal start of type |

## Done when
- Every statement of the table has an oracle fixture, and the rejection its message, line and column in a small test
- The dev corpus still matches every file, and every fixture passes
