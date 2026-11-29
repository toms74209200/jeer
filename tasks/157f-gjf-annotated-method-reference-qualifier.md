# Reproduce GJF's token check on an annotated method reference qualifier

Bounded context: `gjf` (`src/gjf/`).

javac moves a method reference's leading type annotations onto its qualifier (`mref.expr = AnnotatedType(typeAnnos, mref.expr)`, JavacParser 1530), and GJF's token check then fails with `did not generate token "@"`: a GJF bug the oracle reproduces. jeer formats them. Found in task 155cned's review, oracle against jeer, in a method body:
- `@A int[]::new`, `@A a.b::m`, `@A B<C>.D::m` and `@A B<C>[]::new`: `did not generate token "@"` against jeer formatting them; and, found in task 155cnee's fixtures review, `@A B.this::m` and `@A B.super::m`, against jeer leaving them as they are

These are GJF's visitAnnotatedType arms for a member select (MemberSelectTree, JavaInputAstVisitor 1472-1478) and an array type (ArrayTypeTree, 1479), where task 157g is its arm for any other expression (1480-1484).

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- jeer's visitor emits an annotated method reference qualifier as GJF's does, and its token check reports what GJF's does
