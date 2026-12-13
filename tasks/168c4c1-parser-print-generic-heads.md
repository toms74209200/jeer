# Print explicit generic heads, typed segments and nameless lambda parameters

Bounded context: `parser` (`src/parser/`).

The printer in `src/parser/pretty.rs` gives up (`Unprinted`) on an explicit generic invocation head (`Head::Invocation`), on a qualified name with a typed segment (`Segment::Typed`, `x.<T>y`) and on an implicit lambda parameter without its name (`Implicit { name: None }`). The printer serves both an annotation of an annotated qualifier, where gjf defers the input (the annotated leader in `src/gjf/visitor/selectors.rs`), and the type tree of an annotated `instanceof`, where the parser reports `illegal start of expression` at the type instead of the crash. javac's Pretty prints the head's type arguments, drops a typed segment's type arguments and prints a missing name as `<error>`. GJF on JDK 25 rejects each of these, at line 3 for the annotation and with `LINE_UNDEFINED` for the type tree:

- `a.@A(<T>this()) b();`: `java.lang.AssertionError: a.@A(<T>this()) b (...)`
- `a.@A(<T>super()) b();`: `java.lang.AssertionError: a.@A(<T>super()) b (...)`
- `a.@A(x.<T>y.<U>z()) b();`: `java.lang.AssertionError: a.@A(x.y.<U>z()) b (...)`
- `a.@A(x.<T>y.class) b();`: `java.lang.AssertionError: a.@A(x.y.class) b (...)`
- `a.@A((, y) -> 1) b();`: `java.lang.AssertionError: a.@A((<error>,y)->1) b (...)`
- `x = a instanceof @A B<T>[]::m + <T>this();`: `Unexpected type tree: B<T>[]::m + <T>this() (...)`
- `x = a instanceof @A B<T>[]::m + x.<T>y.<U>z();`: `Unexpected type tree: B<T>[]::m + x.y.<U>z() (...)`
- `x = a instanceof @A B<T>[]::m + (, y) -> 1;`: `Unexpected type tree: B<T>[]::m + (<error>,y)->1 (...)`

## Done when
- The printer prints each shape above as javac's Pretty does, and the white-box cases in `src/parser/pretty.rs` that expect `Err(Unprinted)` for the first four annotations expect the printed text
- The gjf rejection of each input above is pinned by an oracle fixture in the rejected tables, and the `a.@A(<T>this())` case leaves gjf's test of constructs of later tasks
- Every fixture and the dev corpus pass
