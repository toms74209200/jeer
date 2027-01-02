# Accept type arguments behind the dimensions of a name

Bounded context: `parser`. Prerequisites: 217z22f and 217z22g.

javac's rule is in 217z22f. `B[]<D> y;` at the start of a statement is a type as well.

Measured at master fce6b0ee0 with the profile gjf. The oracle formats every source but the last one.

| source | jeer |
| --- | --- |
| `class A { a[]<T> x; }` | 1:14: <identifier> expected |
| `class A { a[]<T> x, y; }` | 1:14: <identifier> expected |
| `class A { a[]<T>[] x; }` | 1:14: <identifier> expected |
| `class A { a[]<T>.b[] x; }` | 1:14: <identifier> expected |
| `class A { a[]<T> f() { } }` | 1:14: <identifier> expected |
| `class A extends a[]<T> { }` | 1:20: '{' expected |
| `class A implements a[]<T>, int.x { }` | 1:23: '{' expected |
| `enum A implements a[]<T> { }` | 1:22: '{' expected |
| `class A<T extends a[]<U>> { }` | 1:22: > expected |
| `class A { void f() { B[]<D> y; } }` | 1:23: not a statement |
| `class A { void f() { final a[]<T> x; } }` | 1:31: <identifier> expected |
| `class A { void f() { try { } catch (a[]<T> y) { } } }` | 1:40: <identifier> expected |
| `class A { void f(B[]<D> y) { } }` | 1:21: <identifier> expected |
| `class A { B f = (B[]<D>) x; }` | 1:21: ')' expected |
| `class A { boolean f = x instanceof D(B[]<D> y); }` | 1:41: <identifier> expected |
| `class A { B<C[]<D>> y; }` | 1:16: > or ',' expected |
| `record A(B[]<D> y) { }` | 1:13: <identifier> expected |

The oracle refuses `class A { var[]<T> y; }` with "expected token: '['; generated y instead", and jeer with "1:14: 'var' is not allowed here".

## Done when
- Every row has an oracle fixture in gjf, and `import a.B; class A { a[]<B> x; }` has one in unused-imports
- An error after such a type is reported at javac's line and column
- No generated source that agrees with the oracle today differs, no nesting shape takes more stack, and ordinary sources are parsed no more slowly
- The dev corpus still matches every file, and every fixture passes
