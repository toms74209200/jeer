# Format an annotated void type as google-java-format does

Bounded context: `gjf` (`src/gjf/`).

javac reads `@A void` as an annotated `void` type in TYPE mode, and GJF formats it like an annotated primitive type: `List<@A void> l;`. Task 155cnec makes jeer's parser read it so, as a VoidType node with its annotations, but jeer's visitor formats a VoidType only as a single token and defers the file otherwise, leaving the input as it is. Found in task 155cnec, whose fixtures task added these with skip markers, oracle against jeer, each in a method body with the annotated `void` on its own line:
- `List<` then `@A void` then `> l;`, `x = (` then `@A void` then `) y;`, `this.<` then `@A void` then `>g();`, `List<? extends` then `@A void` then `> l;` and `x = (A &` then `@B void` then `) y;`: the oracle joins each onto one line, against jeer leaving them split

- found in task 155cnec's review, with no fixture yet, the oracle joining or reformatting each where jeer defers it: `<T extends` then `@A void>`, `new B<` then `@A void>()`, `instanceof` then `@A void`, `(@A void & B) y`, `(A & @B @C void) y`, and the annotated primitives `(@A` then `int) y` and `(A &` then `@B int) y`, which go through the same visitAnnotatedType arm (JavaInputAstVisitor 1480-1484, visitPrimitiveType's `case VOID`); jeer defers an annotated primitive type too

## Done when
- The fixtures `void-type-argument-annotated`, `void-cast-annotated`, `void-method-type-argument-annotated`, `void-wildcard-bound-annotated` and `void-cast-intersection-annotated`, each `-after-newline` and `-after-comment`, lose their skip markers and pass
- Oracle fixtures for the review's cases, added in a fixtures task first, pass
- jeer's visitor formats an annotated VoidType and an annotated PrimitiveType as GJF's visitAnnotatedType does
