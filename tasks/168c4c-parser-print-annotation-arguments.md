# Print every annotation argument that GJF prints

Bounded context: `parser` (`src/parser/`).

When an annotated qualifier is called (`a.@A(...) b();`), GJF fails with `java.lang.AssertionError: <the tree as javac prints it> (...)`, and jeer prints the annotation with `Printing` (`src/parser/pretty.rs`). The printer gives up (`Unprinted`) on some argument shapes, so gjf defers the input (the annotated leader in `src/gjf/visitor/selectors.rs`) and returns it unchanged. GJF on JDK 25 rejects each of these at line 3 with the message below:

- `a.@A(<T>this()) b();`: `java.lang.AssertionError: a.@A(<T>this()) b (...)`
- `a.@A(<T>super()) b();`: `java.lang.AssertionError: a.@A(<T>super()) b (...)`
- `a.@A(x + @B B::m) b();`: `java.lang.AssertionError: a.@A(x + @B B::m) b (...)`
- `a.@A(x.<T>y.<U>z()) b();`: `java.lang.AssertionError: a.@A(x.y.<U>z()) b (...)`
- `a.@A(x.<T>y.class) b();`: `java.lang.AssertionError: a.@A(x.y.class) b (...)`

The printer's functions are shared with `Tree`, whose `Unprinted` instanceof.rs turns into a rejection; if `Unprinted` stays reachable there, the annotation path gets total functions of its own reach rather than a change to `Tree`.

## Done when
- Every annotation argument form prints as javac's Pretty does: the printing of an annotation returns a `String`, not a `Result`, and the white-box cases in `src/parser/pretty.rs` that expect `Err(Unprinted)` for the forms above expect the printed text
- `Printing` implements `Display` through that total printing, and its `TryFrom` is written through `Display`, so the new form has a production reader in this task; gjf still binds the `TryFrom` until task 168c4e, and task 168c4f removes it
- The gjf rejection of each form above is pinned by an oracle fixture in the rejected table, and the `a.@A(<T>this())` case leaves gjf's test of constructs of later tasks
- Every fixture and the dev corpus pass
