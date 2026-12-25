# Write the array type of a pattern with one level

Bounded context: `gjf` (`typed_declared` of `src/gjf/visitor/declared.rs`).

When the array type of a binding pattern does not fit on its line, the oracle keeps the element type and the dimensions in one level, while jeer puts only the dimensions into one. With `K` and `V` written 40 times each in `class A { void f() { switch (a) { case final Map<K, V>[] c -> g(); } } }`, the oracle and then jeer give:

```java
      case final Map<
                      KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK,
                      VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>
                  []
              c ->
```

```java
      case final Map<
                  KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK,
                  VVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV>[]
              c ->
```

GJF's rule: `visitBindingPattern` and `visitUnionType` call `declareOne` with an empty `typeWithDims`, so the type is scanned as a whole. For an array type that is `visitArrayType`, or `visitAnnotatedType` when its first dimension is annotated, which opens one level with `plusFour` around the element type and the dimensions. A type without dimensions gets no level. The other callers with an empty `typeWithDims` are `visitTry` and the receiver of `visitFormals`, and jeer has both. `visitVariables` and `visitToDeclare` pass the type with its dimensions, so fields, local variables, a single `catch` type, the enhanced `for`, method and lambda parameters and record components keep the level around the dimensions alone.

`typed_declared` writes the type of all its callers with that level around the dimensions. Its callers are binding patterns, both forms of `catch` and lambda parameters. Only binding patterns and the last alternative of a union `catch` change; a single `catch` type and lambda parameters go through `visitToDeclare`.

Measured on master 24a4ce57 with generated sources: `instanceof`, `case` of statements and expressions with and without a guard, record patterns, one inside another too, with zero to three dimensions, a modifier or none, and a comment or none in each gap:

| source | jeer |
| --- | --- |
| `Map<K, V>[]`, `Map<K, V>[][]` or `Map<K, V> @X []` too long for its line in `a instanceof`, `case` or a component of a record pattern | differs |
| any array type at these places with a line comment between the element type and the dimensions, such as `a instanceof B // d` before `[] c` | differs |
| `B[]` or `B<C>[]` at these places when another comment moves the dimensions to a line of their own | differs |
| the last alternative of a union `catch` with dimensions, in each of these forms | differs |
| the same types without dimensions, at each of these places | agrees |
| `B[]`, `B<C>[]` or a name of 66 characters with `[]` that fits | agrees |
| a single `catch` type, a parameter of a lambda or a method, a record component, the variable of an enhanced `for` | agrees |

javac refuses a generic array type without a modifier after `case`, also in a record pattern there (`case Map<K, V>[] c`), so the sources of those have `final` or an annotation.

A union with an array type parses but does not compile, so only the patterns matter for real code. The oracle crashes on a union whose name has dimensions of its own (`catch (Q | B c[])`), which jeer formats; that is not part of this task.

## Done when
- Each row that differs gives the oracle's output, and each row that agrees still does
- Oracle fixtures of our own in the gjf table cover a long generic array type and a line comment before the dimensions in `instanceof`, in `case` and in a record pattern, and an array type in a union `catch`
- The dev corpus still matches every file, and every fixture passes
