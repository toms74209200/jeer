# Parse nested annotations of a type in near-linear time

Bounded context: `parser`.

The argument of an annotation can hold a class body, and that body can hold the next annotation at the same place. Where a grammar reads the annotation more than once from the same token, every level multiplies the time. `javac` parses such a file with 500 levels in 3 ms, and jeer was stopped after 12 s of processor time:

```java
class A { void f(int a @X(new A() { void f(int a @X(...) []) {} }) []) {} }
```

## Measured

At 5bf2a28fe, a release build with the profile `cst-roundtrip`, least of three runs, limited to 1.5 GB of memory and 12 s. `#` is `@X`, or `@X(new A() { member })` with the member of the row again. Times in ms by the number of levels. The table is a selection of the measured members: others of the same places, such as the dimension of a field, grow by the same factors. The dimension of a record component was measured in the same way on the first parser that accepts it.

| place | member | 8 | 12 | 16 | factor per level |
| --- | --- | --- | --- | --- | --- |
| dimension of a parameter | `void f(int a # []) {}` | 4.0 | 30 | 431 | 2 |
| dimension of a record component | `record B(int a # []) {}` | 4.2 | 30 | 437 | 2 |
| dimension of a local variable | `void f() { int a # []; }` | 4.1 | 31 | 452 | 2 |
| dimension of a method | `int f() # [] { return a; }` | 4.3 | 34 | 492 | 2 |
| dimension of a lambda parameter | `Object o = (int a # []) -> 1;` | 5.1 | 45 | 674 | 2 |
| dimension of a cast | `Object o = (int # []) b;` | 4.7 | 40 | 603 | 2 |
| dimension of an `instanceof` | `Object o = a instanceof B # [];` | 4.7 | 41 | 605 | 2 |
| dimension of a type argument | `B<C # []> a;` | 4.4 | 35 | 520 | 2 |
| annotated ellipsis | `void f(int # ... a) {}` | 3.9 | 29 | 411 | 2 |
| dimension of a local type | `void f() { int # [] a; }` | 333 | 5275 at 10 levels | | 4 |
| dimension of a class as a local type | `void f() { B # [] a; }` | 352 | 5799 at 10 levels | | 4 |
| dimension in a `for` | `void f() { for (int a # [] : b) {} }` | 438 | 7353 at 10 levels | | 4 |
| dimension of a class in a method reference | `Object o = B # []::new;` | 4.3 | 35 | 513 | 2 |
| dimension after a size | `Object o = new int[1] # [];` | 4.7 | 41 | 615 | 2 |
| segment of a type | `A.# B a;` | 3.7 | 24 | 353 | 2 |
| segment of a local type | `void f() { A.# B a; }` | 39 | 3023 | | 3 |
| type argument of a local type | `void f() { B<# C> a; }` | 5.4 | 52 | 773 | 2 |
| member class | `# class B {}` | 3.5 | 22 | 316 | 2 |
| local class or record | `void f() { # class B {} }` | 35 | 2653 | | 3 |
| return type after type parameters | `<T> # B f() {}` | 3.8 | 27 | 398 | 2 |

An annotation of a field, a parameter, a type parameter, a local variable, a pattern, an enum constant, a cast, a `new` or a wildcard takes 13 to 25 ms at 500 levels.

`javac` reads each of these places once: `bracketsOpt` of `JavacParser` (JDK 25) takes the annotations and only then looks for `[`, and `blockStatement` passes the modifiers it read to the class or the variable. Its parser takes 2 to 16 ms at 500 levels.

## Causes

- `DIMENSIONS` in `src/parser/types.rs` is `Many(Map(Seq(Peek(DIMENSION), DIMENSION), ..))`, which reads every dimension twice. In a throwaway parser with `Many(DIMENSION)`, 8 of the 13 rows with an annotated dimension no longer grow by a factor per level. At 500 levels the dimensions of a parameter and of a record component took 450 to 461 ms (see below), and those of a local variable, a method, a lambda parameter, a cast, an `instanceof` and a type argument took 16 to 22 ms. The other 5 rows still grow, by the causes below: a local type, a class as a local type, a `for`, a class in a method reference and a dimension after a size. `Many(DIMENSION)` is not the fix: it refuses an annotated ellipsis, whose annotations have no `[` after them, with `'[' expected`. That place needs the annotations that were read without a dimension
- `class_type!` in `src/parser/types.rs` looks ahead with `Peek(Ahead(Seq(DOT, ANNOTATIONS), MEMBER_START))` and then reads the segment
- `Classify` in `src/parser/blocks.rs` reads a type to decide what a statement is, and `LocalStatement` and `ForInitGrammar` read it again with `TYPE`. For a class it also looks ahead with `Peek(Ahead(ANNOTATIONS, ..))`. With each dimension read once, `int # [] a;` still has the factor 2 and `B # [] a;` the factor 3
- `each` in `src/parser/blocks.rs` looks ahead over the dimensions for the `:` and then reads them
- `TypedStart` and `ArrayEnd` in `src/parser/names.rs` look ahead with `Peek(Ahead(ANNOTATIONS, ..))`
- `src/parser/creators.rs` tries the annotations of a dimension without a size as those of a sized one first
- `MemberGrammar` in `src/parser/declarations.rs` and `LocalStatement` with `class` in `src/parser/blocks.rs` read the modifiers to find a class, and `TypeDeclarationGrammar` reads them again
- `declared` in `src/parser/declarations.rs` reads the annotations after the type parameters, and `Head::Typed` starts again before them

The projection of `VariableDeclaratorId` in `src/parser/declarations.rs` clones the dimensions, so once the parse is linear every level copies all levels inside it. That is why a parameter or a record component took 450 to 461 ms at 500 levels in the throwaway parser while a local variable took 19 ms.

Each cause can be fixed on its own. Slice the task by cause when the change is too large for one review.

## Done when
- Each row of the table takes at most 1.25 times the instructions per byte at 2000 levels over 500
- `scripts/check-parse-scaling.sh` has a shape with nested annotated dimensions of a parameter, and one for each other cause
- An annotated ellipsis and annotations before a missing `[` give the output or the message they give now
- The dev corpus still matches every file, and every fixture passes
