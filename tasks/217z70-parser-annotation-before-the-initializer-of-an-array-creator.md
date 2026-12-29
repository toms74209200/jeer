# Report the crash of javac at an annotation before the initializer of an array creator

Bounded context: `parser`. Prerequisite: none.

When annotated brackets of an array creator are followed by an array initializer, javac casts the element type to an annotated type. An annotation without brackets between the two leaves an erroneous element type, so the cast throws. jeer reports the error that javac logged before. Both refuse the source; the message and the place differ. The message of the oracle is in full `java.lang.ClassCastException: class com.sun.tools.javac.tree.JCTree$JCErroneous cannot be cast to class com.sun.tools.javac.tree.JCTree$JCAnnotatedType (com.sun.tools.javac.tree.JCTree$JCErroneous and com.sun.tools.javac.tree.JCTree$JCAnnotatedType are in module jdk.compiler of loader 'app')`, without a place. Measured at 37b3b7f40 in the profiles gjf and unused-imports, with the same answers:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { Object o = new int @X[] @Y { }; }` | java.lang.ClassCastException: ... | 1:35 illegal start of expression |
| `class A { Object o = new int @X[] @Y { 1 }; }` | java.lang.ClassCastException: ... | 1:35 illegal start of expression |
| `class A { Object o = new int @X[] @Y() { }; }` | java.lang.ClassCastException: ... | 1:35 illegal start of expression |
| `class A { Object o = new A @X[] @Y @Z { 1, 2 }; }` | java.lang.ClassCastException: ... | 1:33 illegal start of expression |
| `class A { Object o = new int @X[] @Y { } 1; }` | java.lang.ClassCastException: ... | 1:35 illegal start of expression |
| `class A { Object o = new int @X[] @Y { }` | java.lang.ClassCastException: ... | 1:35 illegal start of expression |
| `class A { Object o = new int [] @Y { }; }` | 1:33 illegal start of expression | the same |
| `class A { Object o = new int @X[] [] @Y { }; }` | 1:38 illegal start of expression | the same |
| `class A { Object o = new int @X[]@X[] @Y { }; }` | 1:39 illegal start of expression | the same |
| `class A { Object o = new int @X[] @Y; }` | 1:35 illegal start of expression | the same |

## Done when
- Every row is reported as the oracle does, pinned by small tests, with an oracle fixture
- No other array creator changes its answer
- The dev corpus still matches every file, and every fixture passes
