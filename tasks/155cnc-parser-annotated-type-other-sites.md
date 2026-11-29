# Report annotations after a type at the other sites as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reads type annotations after a type and, unless a `[` (or a parameter's `...`) follows them, reports an illegal start at the first one, `illegal start of type` in TYPE mode and `illegal start of expression` in EXPR mode, as a statement without modifiers is read (`illegal()`, JavacParser 540-546): term3's `illegal(annos.head.pos)` after a name, and bracketsOpt's `illegal(nextLevelAnnotations.head.pos)` after a primitive or the dimensions. Tasks 155cna and 155cnb report this for a generic statement and a local declaration with modifiers; the other sites still give another message. Found in task 155cnb's fixtures task, oracle against jeer, with the annotation on its own line:
- in a method body, a statement without modifiers: `int` then `@A` then `x;`: `L4 ... illegal start of expression` against `3:5: not a statement` (`a` then `@A` then `x;` already matches)
- a field: `a` then `@A` then `x;` and `a<b>` then `@A` then `x;`: `L3 ... illegal start of type` against `<identifier> expected` on the line before
- a parameter: `void f(a` then `@A` then `x) {}` and `void f(final int` then `@A` then `x) {}`: `L3 ... illegal start of type` against jeer formatting them
- found in its fixtures task, each with the annotation on its own line: in a method body `a[]` then `@A` then `x;` and `a.b` then `@A` then `x;`: `L4 ... illegal start of expression` against `3:7: illegal start of expression` and `3:5: not a statement`; `g((a` then `@A` then `x) -> 1);`: `L4 ... illegal start of expression` against `4:9: <identifier> expected`; `try {} catch (a` then `@A` then `e) {}`: `L4 ... illegal start of type` against `3:20: <identifier> expected`; in a class body, a field `int` then `@A` then `x;` and `final a` then `@A` then `x;`, and a method `a` then `@A` then `f() {}` and `int` then `@A` then `f() {}`: `L3 ... illegal start of type` against `<identifier> expected` on line 2; a parameter `void f(a<b>` then `@A` then `x) {}`: `L3 ... illegal start of type` against jeer formatting it; `record R(a` then `@A` then `x) {}`: `L2 ... illegal start of type` against `1:11: <identifier> expected`
- `void f(a @A ... x) {}`, the annotations before a parameter's `...`, formats

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment (the varargs one across a comment here, and across a newline in task 157c, where jeer's formatter differs), and pass
- The parser reports each with javac's message at javac's line
