# Format an annotated select in an expression as google-java-format does

Bounded context: `gjf` (`src/gjf/`).

At the start of a statement javac reads `a.@A B` as `AnnotatedType(@A, Select(a, B))`, and a further select or call takes it as its expression; GJF formats it through visitAnnotatedType's arm for a member select (JavaInputAstVisitor 1472-1478): the expression, `.`, the annotations with no break, a `breakToFill(" ")` and the name. Task 155cnefa makes jeer's parser read it as javac does, into the class type a declaration's `a.@A B` already is; the visitor formats it otherwise. Found in task 155cnefa's fixtures task, in a method body: the oracle's output (the `annotated-qualified-statement` fixtures' `expected.java`) against jeer's with a local, uncommitted parse of `a.@A` and the name as that class type, which jeer itself rejects with `<identifier> expected` until task 155cnefa:
- `a.` then `@A` then `B.c();` on three lines: the oracle joins it to `a.@A B.c();`, jeer keeps the breaks
- `a. /* a comment */ @A /* another comment */ B.c();` (the comments spanning lines): the oracle drops the space after the `.` (`a./* a comment`), jeer keeps it

Task 157f is the same arm's token check failing on a method reference's qualifier.

## Done when
- The `annotated-qualified-statement-after-newline` and `-after-comment` fixtures lose their skip markers and pass
- jeer's visitor formats an annotated select in an expression as visitAnnotatedType's member select arm does
