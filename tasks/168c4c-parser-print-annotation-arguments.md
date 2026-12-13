# Print every annotation argument that GJF prints

Bounded context: `parser` (`src/parser/`).

When an annotated qualifier is called (`a.@A(...) b();`), GJF fails with `java.lang.AssertionError: <the tree as javac prints it> (...)`, and jeer prints the annotation with `Printing` (`src/parser/pretty.rs`). The printer gives up (`Unprinted`) on some argument shapes, so gjf defers the input (the annotated leader in `src/gjf/visitor/selectors.rs`) and returns it unchanged. GJF on JDK 25 rejects each of these at line 3 with the message below:

- `a.@A(<T>this()) b();`: `java.lang.AssertionError: a.@A(<T>this()) b (...)`
- `a.@A(<T>super()) b();`: `java.lang.AssertionError: a.@A(<T>super()) b (...)`
- `a.@A(x + @B B::m) b();`: `java.lang.AssertionError: a.@A(x + @B B::m) b (...)`
- `a.@A(x.<T>y.<U>z()) b();`: `java.lang.AssertionError: a.@A(x.y.<U>z()) b (...)`
- `a.@A(x.<T>y.class) b();`: `java.lang.AssertionError: a.@A(x.y.class) b (...)`

## Done when
- The printer prints each of these shapes, and every other annotation argument shape that falls to an `Unprinted` arm, as javac's Pretty does; the white-box cases in `src/parser/pretty.rs` that expect `Err(Unprinted)` for them expect the printed text
- The gjf rejection of each is pinned by an oracle fixture in the rejected table, and the `a.@A(<T>this())` case leaves gjf's test of constructs of later tasks
- If no annotation can fail to print any more, `Printing` also gets an infallible conversion beside its `TryFrom`, which gjf still binds until task 168c4f reads the new one; task 168c4g removes the `TryFrom`
- Every fixture and the dev corpus pass
