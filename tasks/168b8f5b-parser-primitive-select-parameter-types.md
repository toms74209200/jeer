# Accept a primitive type with selects in a record component or formal parameter

Bounded context: `parser` (`src/parser/`). Second of the staged tasks 168b8f5a-168b8f5c, after task 168b8f5a. Found while cutting tasks 168b8f1-168b8f4, as the same form in another position.

javac reads a formal parameter's and a record component's type with formalParameter's parseType (JavacParser 5406-5434, the call at 5417), whose term3 reads a primitive type through bracketsSuffix (1701-1704, 2510-2540, which in TYPE mode leaves the dot to term3Rest), so a type that selects members of a primitive type, or of an array type, is read there as in a cast. `ParameterTypeGrammar` (src/parser/declarations.rs), which both share, reads `UNRESTRICTED_UNCHECKED_TYPE_OR_VOID` instead and stops at the dot.

The oracle (`scripts/oracle.sh gjf`, JDK 25) formats each of these unchanged, and jeer's parser refuses each (`1:13: <identifier> expected`, or `1:15:` for `int[].x`; in a method, `class A { void m(int.x a) {} }`, `1:21:`):
- `record R(int.x a) {}`, `record R(int.x[] a) {}`, `record R(int.x.y a) {}`, `record R(int.x<T> a) {}`, `record R(int[].x a) {}`, `record R(A[].x a) {}`, `record R(int.x... a) {}`, `record R(@B int.x a) {}`, `record R(int.@B x a) {}`
- `class A { void m(int.x a) {} }`, and with `int.x[] a`, `int.x.y a`, `int.x<T> a`, `int[].x a`, `A[].x a`, `int.x... a`, `int.x a[]` and the receiver `int.x this` in its place

Both refuse `record R(void.x a) {}` (oracle `<identifier> expected`, jeer `1:14: <identifier> expected`), and jeer must keep doing so.

The cut on the scratch copy:
- `Parameter::Formal`, `Parameter::Receiver` gain `rest: TypeRest`, and `Component` gains `rest: Box<TypeRest>` (unboxed, the field makes `Form::Record` 216 bytes larger than `Form::Class`, which `clippy::large_enum_variant` in `scripts/lint.sh` refuses); the projection reads each as `rest.on(project(Construct::TypeOrVoid(ty)))`
- `ParameterTypeGrammar` reads `Pushing(Check(Selects(UNCHECKED_TYPE_OR_VOID), ..))` into an `ArgumentType`, checking the restriction only of a type with no selects, as `UNRESTRICTED_SELECTED_TYPE_OR_VOID` does (its check closure becomes a named const both share); `UNRESTRICTED_UNCHECKED_TYPE_OR_VOID` has no other reader and goes
- gjf, which ignores the rest after task 168b8f5a, makes jeer refuse each case above with its token check (`expected token: '.'; generated a instead`, or `'['` after brackets) instead of the parser's error; no fixture or small test changes, and task 168b8f5c formats them

## Done when
- The parser accepts each case above, with a small test of each in the parser's member or type declaration table, and still refuses `record R(void.x a) {}`
- Every fixture and the dev corpus pass
