# Reproduce GJF's token check on an annotated method reference qualifier

Bounded context: `gjf` (`src/gjf/`).

javac moves a method reference's leading type annotations onto its qualifier (`mref.expr = AnnotatedType(typeAnnos, mref.expr)`, JavacParser 1530), and GJF's token check then fails with `did not generate token "@"`: a GJF bug the oracle reproduces. jeer formats them. Found in task 155cned's review, oracle against jeer, in a method body:
- `@A int[]::new`, `@A a.b::m`, `@A B<C>.D::m` and `@A B<C>[]::new`: `did not generate token "@"` against jeer formatting them

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- jeer's visitor emits an annotated method reference qualifier as GJF's does, and its token check reports what GJF's does
