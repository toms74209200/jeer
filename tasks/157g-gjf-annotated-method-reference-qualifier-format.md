# Format an annotated method reference qualifier as google-java-format does

Bounded context: `gjf` (`src/gjf/`).

javac moves a method reference's leading type annotations onto its qualifier (`mref.expr = AnnotatedType(typeAnnos, mref.expr)`, JavacParser 1530), and GJF formats the reference with the annotations before the qualifier, through visitAnnotatedType's arm for a qualifier that is an expression (JavaInputAstVisitor 1480-1484), where task 157f is its token check failing on a qualifier GJF emits without the `@`. Task 155cnee makes jeer's parser accept these as javac does; joining them onto one line is the visitor's, which defers them. Found in task 155cned's review and task 155cnee's fixtures task and its review, oracle against jeer, in a method body with the annotation on its own line:
- `x =` then `@A` then `"s"::length;`, `this::m;`, `super::m;`, `new B()::m;`, `'c'::m;`, `1::m;`, `true::m;`, `null::m;`, `new B[0]::m;`, `"s".length()::m;` and `a.f()::m;`: the oracle joins them, against jeer rejecting them until task 155cnee and deferring them after
- `B::m;`, `B<C>::m;` and `a[0]::m;`, which jeer's parser already reads: the oracle joins them, against jeer deferring them; their `-after-comment` fixtures already pass, the oracle's output there being its input

## Done when
- The `-after-newline` fixtures of `annotated-literal`, `-this`, `-super`, `-new`, `-char`, `-integer`, `-boolean`, `-null`, `-array-creation`, `-call`, `-select-call`, `-name`, `-generic-name` and `-array-access-method-reference` lose their skip markers and pass
- jeer's visitor formats an annotated method reference qualifier as visitAnnotatedType's expression arm does
