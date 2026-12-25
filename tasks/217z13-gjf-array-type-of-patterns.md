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

GJF's rule: `visitBindingPattern` and `visitUnionType` call `declareOne` with an empty `typeWithDims`, so the type is scanned as a whole. For an array type that is `visitArrayType`, which opens one level with `plusFour` around the element type and the dimensions. A type without dimensions gets no level. The other callers with an empty `typeWithDims` are `visitTry` and the receiver of `visitFormals`, and jeer has both. `visitVariables` and `visitToDeclare` pass the type with its dimensions, so fields, local variables, a single `catch` type, the enhanced `for`, method and lambda parameters and record components keep the level around the dimensions alone.

`typed_declared` writes the type of all its callers with that level around the dimensions. Its callers are binding patterns, both forms of `catch` and lambda parameters.

Measured on the branch of the task of resources (master 4314c90f with that change), with no modifier, `final` or `@X`, and with no comment, `// d`, `/* d */` or `/** d */` before the name or after `@X`:

| source | jeer |
| --- | --- |
| `Map<K, V>[]`, `Map<K, V>[][]` or `Map<K, V> @X []` too long for its line in `a instanceof`, `case` or a component of a record pattern | differs |
| `B<C>[]` as a component of a record pattern after a block comment that fills the line | differs |
| the last alternative of a union `catch` with dimensions, after `@X` with a comment that ends its line | differs |
| the same types without dimensions, at each of these places | agrees |
| `B[]`, `B<C>[]` or a name of 66 characters with `[]` that fits | agrees |
| a single `catch` type, a parameter of a lambda or a method, a record component, the variable of an enhanced `for` | agrees |

A union with an array type parses but does not compile, so only the patterns matter for real code. A throwaway change that wrote the type of a pattern and of the last alternative with `typed_type` or `typed_type_or_void` made every row agree.

## Done when
- Each row that differs gives the oracle's output, and each row that agrees still does
- Oracle fixtures of our own in the gjf table cover a long generic array type in `instanceof`, in `case` and in a record pattern, and an array type in a union `catch`
- The dev corpus still matches every file, and every fixture passes
