# Keep an array creation as a default value on the line of `default`

Bounded context: `gjf` (`typed_method` of `src/gjf/visitor/declarations.rs`).

For `@interface C { int[] b() default new int[] {1, 2,}; }` the oracle keeps the array creation on the line of `default`, while jeer breaks before it:

```java
  int[] b() default new int[] {
    1, 2,
  };
```

```java
  int[] b() default
      new int[] {
        1, 2,
      };
```

GJF's rule: `visitMethod` asks whether the kind of the default value is `NEW_ARRAY`. If so, it opens a level with `minusFour` and writes a space before the value. Any other value gets a level with `ZERO` and `breakToFill(" ")`. The kind `NEW_ARRAY` covers `{1, 2}`, `new int[] {1, 2}` and `new int[2]`. A parenthesis, a cast, a conditional or a selector around the array has a kind of its own.

`typed_method` takes the first way for `ElementValue::Array` only, which is `{1, 2}`. An array creation is an `ElementValue::Expression` and takes the second way. `creation` of `src/gjf/visitor/expressions.rs` already tells whether a whole value is an array creation.

Measured at master cc6f1729, with the value after `default` in the source above:

| source | jeer |
| --- | --- |
| `new int[] {1, 2,}`, `new int[] {aaaaaaaaaaaa, 1,}`, `new int[][] {{1, 2,}}` | differs |
| `new int[] {...}` with two elements of 47 characters and no trailing comma | differs |
| `new int[...]` with a size of 80 characters | differs |
| `new int[] {1, 2,}` after `/* d */`, or after `// d` and a newline | differs |
| `{1, 2}`, `{1, 2,}`, `{aaaaaaaaaaaa, 1,}`, `{...}` with two elements of 47 characters | agrees |
| `{1, 2,}` after `/* d */`, or after `// d` and a newline | agrees |
| `new int[] {1, 2}`, `new int[] {aaaaaaaaaaaa, 1}`, `new int[] {}`, `new int[2]`, `new int[2][]` | agrees |
| `new int[] {1, 2}` or `new int[2]` after either comment | agrees |
| `(new int[] {1, 2,})`, `(int[]) new int[] {1, 2,}`, `a ? new int[] {1, 2,} : b`, `new int[] {1, 2,}.length` | agrees |

## Done when
- Each row that differs gives the oracle's output, and each row that agrees still does
- Oracle fixtures of our own in the gjf table cover an array creation with elements and one with a size as a default value, one after a comment, and the enclosed forms that keep the break
- The dev corpus still matches every file, and every fixture passes
