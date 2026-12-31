# Read a block behind the modifier `default` as an initializer

Bounded context: `parser`. Prerequisite: none.

`JavacParser.classOrInterfaceOrRecordBodyDeclaration` (JDK 25) reads a brace behind the modifiers as an initializer when there are no annotations and `mods.flags & Flags.StandardFlags & ~Flags.STATIC` is zero. `default` is not among the `StandardFlags`, so a block behind `default`, with or without `static`, is an initializer to javac. In an interface and in a record it logs an error at the brace and reads the block all the same.

jeer refuses the brace, and marks the failure as `Reason::ReadPast` because javac read on. That mark goes with this task.

google-java-format then refuses the source because it writes the initializer without the modifier, but the unused import step of the profile unused-imports accepts it, where jeer refuses it wrongly. Measured at the head of 217z25d; jeer reports the same in both profiles, the oracle too but for the marked rows, which it accepts in unused-imports:

| source | oracle, gjf | jeer |
| --- | --- | --- |
| `class A { default { } }` (marked) | 1:11 expected token: 'default'; generated { instead | 1:19 illegal start of type |
| `class A { default { int x = 1; } }` (marked) | 1:11 expected token: 'default'; generated { instead | 1:19 illegal start of type |
| `enum E { ; default { } }` (marked) | 1:12 expected token: 'default'; generated { instead | 1:20 illegal start of type |
| `class A { Object o = new B() { default { } }; }` (marked) | 1:32 expected token: 'default'; generated { instead | 1:40 illegal start of type |
| `void f() { class B { default { } } }` (marked) | 1:22 expected token: 'default'; generated { instead | 1:30 illegal start of type |
| `class A { default static { } }` (marked) | 1:11 expected token: 'default'; generated static instead | 1:26 illegal start of type |
| `class A { default { } int 1; }` | 1:26 <identifier> expected | 1:19 illegal start of type |
| `interface I { default { } }` | 1:23 initializers not allowed in interfaces | 1:23 illegal start of type |
| `@interface I { default { } }` | 1:24 initializers not allowed in interfaces | 1:24 illegal start of type |
| `record R(int a) { default { } }` | 1:27 instance initializers not allowed in records | 1:27 illegal start of type |
| `class A { default {` | 1:20 reached end of file while parsing | 1:19 illegal start of type |
| `class A { default { int 1; } }` | 1:21 not a statement | 1:19 illegal start of type |
| `class A { default { int 1; } #` | 1:21 not a statement | 1:30 illegal character: '#' |
| `class A { @X default { } }` | 1:22 illegal start of type | the same |
| `class A { public default { } }` | 1:26 illegal start of type | the same |
| `default { }` | 1:9 class, interface, annotation type, enum, record, method or field expected | the same |

Check first what `gjf` does with the modifier of an initializer: if it does not refuse the marked rows with the oracle's message, slice this task by context.

## Done when
- Every row is reported as the oracle does in both profiles, pinned by small tests, and an accepted one by an oracle fixture in unused-imports
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
