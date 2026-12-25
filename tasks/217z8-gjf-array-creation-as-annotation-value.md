# Lay out an array creation as an annotation value like the array of a member value

Bounded context: `gjf` (`typed_element_value` of `src/gjf/visitor/annotations.rs` and `typed_initialized_array` of `src/gjf/visitor/arrays.rs`).

For `@B(new int[] {aaaaaaaaaaaa, 1,}) class A { }` the oracle writes one element per line, while jeer fills the line:

```java
@B(new int[] {
  aaaaaaaaaaaa,
  1,
})
```

```java
@B(new int[] {
  aaaaaaaaaaaa, 1,
})
```

GJF's rule: `visitArrayInitializer` sets `inMemberValuePair` when the `NewArrayTree` or its parent in the path is an annotation, and then an array with an element of ten characters or more has no level of its own for its elements. A `NewArrayTree` is both `{1, 2}` and `new int[] {1, 2}`. `visitAnnotationArgument` scans the value without the assignment in the path, so `c = new int[] {...}` counts too.

`typed_initialized_array` always passes `None` as the distance to the annotation.

Measured at master 9c81fdc9:

| source | jeer |
| --- | --- |
| `@B(new int[] {aaaaaaaaaaaa, 1,})`, on a type, a field or as an element of another annotation's array | differs |
| `@B(c = new int[] {aaaaaaaaaaaa, 1,})`, alone or before `d = 1` | differs |
| `@B(new int[] {...})` with two elements of 47 characters and no trailing comma | differs |
| `@B(new int[] {1, 2,})`, or elements that fit on one line without a trailing comma | agrees |
| `@B(new int[][] {{aaaaaaaaaaaa, 1,}})`, `@B({new int[] {aaaaaaaaaaaa, 1,}})` | agrees |
| `@B((new int[] {aaaaaaaaaaaa, 1,}))`, the same after a cast or in a conditional | agrees |

A throwaway change that passes the distance of the value to `typed_initialized_array` made every row agree, and every accepted source of 2,418 generated ones of the form `@B(new int[] {...})`.

## Done when
- Each row that differs gives the oracle's output, and each row that agrees still does
- Oracle fixtures of our own in the gjf table cover an array creation as the only value and as a named value of an annotation, and white-box tests check each answer of the distance
- The dev corpus still matches every file, and every fixture passes
