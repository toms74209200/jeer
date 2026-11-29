# Read void as a declared type as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

In TYPE mode javac's term3 passes `void` on as `TypeIdent(VOID)`, with its annotations and no dimensions, for Attr to reject. Tasks 155cnea, 155cneb and 155cnec read it so through `type_or_void` at casts, instanceof, type arguments, patterns, bounds and lambda parameters; the declaration sites below still read a type through `ty()` or `unchecked_type`. Found in task 155cnec's review, oracle against jeer:
- the oracle formats, jeer reports `illegal start of type`: method parameters `void f(void x) {}` and `void f(@A void x) {}`, record components `record R(void x) {}` and `record R(void... x) {}` (`declarations.rs`, the formal parameter and record component reads), `class A extends void {}`, `class A implements void {}`, `interface I extends void {}`, `catch (void e) {}` and `catch (A | void e) {}`, and locals `final void x;` and `@A void x;`
- a lambda parameter read since 155cnec, with another message: `(void[] x) -> {}`: `',', ')', or '[' expected` against `<identifier> expected`; `(void @A ... x) -> {}`: `illegal start of expression` against `<identifier> expected`
- the same on master: `(A & @interface) y`, `<T extends A & @interface>` and `permits void` give `<identifier> expected` against jeer's `illegal start of type`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reads each as javac does, formatting the accepted ones and reporting the others with javac's message at javac's line
