# Accept primitive types with selects in casts and case labels

Bounded context: `parser` (`src/parser/`). Last of the staged tasks 168b8f1-168b8f4, after task 168b8f3. Found by task 168b8, while checking type tests over a primitive type with selects (`a instanceof int.x`) on the oracle.

javac's parser reads a type that selects members of a primitive type (`int.x`, which only attribution rejects) wherever it reads a type. The oracle (`scripts/oracle.sh gjf`, JDK 25) formats each case below unchanged, while jeer's parser refuses it:
- `v = (int.x) a;`: jeer `3:13: ')' expected`
- `v = (int.x[]) a;`: jeer `3:13: ')' expected`
- `v = (A & int.x) a;`: jeer `3:17: ')' expected`
- `case int.x y -> {}`: jeer `4:15: <identifier> expected`
- `case int.x(var y) -> {}`: jeer `4:15: <identifier> expected`
- `case R(int.x y) -> {}`: jeer `4:17: <identifier> expected`

A review asked for further shapes of the same type (more selects, brackets, type arguments, nesting); the oracle formats each of these unchanged too, and jeer refuses each (casts on line 3 of a method body, case labels on line 4 of a `switch (a)`):
- `v = (int.x.y) a;`: jeer `3:13: ')' expected`
- `v = (int.x<T>) a;`: jeer `3:13: ')' expected`
- `v = (int.x<T>.y) a;`: jeer `3:13: ')' expected`
- `v = (int.x<T>[]) a;`: jeer `3:13: ')' expected`
- `v = (int.x[][]) a;`: jeer `3:13: ')' expected`
- `v = (int.x.y[]) a;`: jeer `3:13: ')' expected`
- `v = (A & int.x.y) a;`: jeer `3:17: ')' expected`
- `v = (A & int.x<T>) a;`: jeer `3:17: ')' expected`
- `case int.x[] y -> {}`: jeer `4:15: <identifier> expected`
- `case int.x.y y -> {}`: jeer `4:15: <identifier> expected`
- `case int.x<T> y -> {}`: jeer `4:15: <identifier> expected`
- `case int.x<T>(var y) -> {}`: jeer `4:15: <identifier> expected`
- `case int.x.y(var y) -> {}`: jeer `4:15: <identifier> expected`
- `case R(int.x[] y) -> {}`: jeer `4:17: <identifier> expected`
- `case R(int.x.y y) -> {}`: jeer `4:17: <identifier> expected`
- `case R(int.x<T> y) -> {}`: jeer `4:17: <identifier> expected`
- `case R(int.x(var z)) -> {}`: jeer `4:17: <identifier> expected`

javac reads these selects in `term3Rest`, after any brackets, so a select after brackets is the same shape, of a primitive or a class type; the oracle formats these unchanged, and jeer refuses them in a cast or a pattern while it already accepts them after `instanceof` (`a instanceof int[].x`, `a instanceof A[].x`) and in a type argument (`(List<int[].x>) a`):
- `v = (int[].x) a;`: jeer `3:15: ')' expected`
- `v = (int[].x[]) a;`: jeer `3:15: ')' expected`
- `v = (A[].x) a;`: jeer `3:13: ')' expected`
- `case int[].x y -> {}`: jeer `4:17: <identifier> expected`
- `case A[].x y -> {}`: jeer `4:15: <identifier> expected`
- `case R(int[].x y) -> {}`: jeer `4:19: <identifier> expected`

Both refuse these, and jeer must keep doing so: `int.x y = 1;` (oracle L3 `class expected`, jeer `3:9: class expected`), `v = (void.x) a;` (oracle L3 `')' expected`, jeer `3:14: ')' expected`), `v = (void[].x) a;` (oracle L3 `')' expected`, jeer `3:14: ')' expected`), `v = (int.x[].y) a;` (oracle L3 `')' expected`, jeer `3:13: ')' expected`) and `case int.x[].y y -> {}` (oracle L4 `<identifier> expected`, jeer `4:15: <identifier> expected`).

The cast reads its type and bounds with `Finished(TYPE_OR_VOID)` and checks the restriction only of a type with no selects (as the type argument does), and a pattern reads its type with `Finished(TYPE_OR_VOID)` into the rest task 168b8f2 added. The old form, `AsRef<TypeOrVoid> for Unrestricted<ArgumentType>`, and the conversion from `Unrestricted<TypeOrVoid>` go. No gjf site breaks on the scratch copy; with tasks 168b8f1-168b8f3 there, jeer formatted the three casts and `case int.x y` as the oracle does.

## Done when
- The parser accepts every accepted case above, with a small test of each in the parser's cast and pattern tables, and still refuses the five refused ones at their oracle lines with their messages
- `jeer --stdin --profile gjf` formats each accepted case unchanged, as the oracle does; a case it formats otherwise is recorded, before this task is done, in a new gjf task sorted after this one
- The old form is gone
- Every fixture and the dev corpus pass
