# Format annotations and their values from the typed tree

Bounded context: `gjf` (`src/gjf/`). Part of task 168b.

GJF's visitAnnotation and its element values over the new parser's types, as the other tasks of 168b do: an annotation's arguments (`@A(x)`, `@A(a = 1, b = {2, 3})`) and each value through the typed expression visit, so a call, a creation or a lambda inside a value (`@A(f(x))`, `@A(new B(() -> {}) {})`) is visited from its own type instead of the `Node` visitor's `Argued::Node` and `Head::Node`.

## Done when
- Every annotation the typed visitor reaches from its parent's type is visited from its own type, with its values through the typed expression visit, and no deferral
- Every fixture and the dev corpus pass
