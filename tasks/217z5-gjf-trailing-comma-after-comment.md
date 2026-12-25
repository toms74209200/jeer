# Take the comma after a comment as no trailing comma of an array

Bounded context: `gjf` (`array_layout` of `src/gjf/visitor/expressions.rs`).

For `class A { int[] a = {1, 2 /* d */ ,}; }` the oracle keeps the array on one line, while jeer puts its elements on lines of their own:

```java
  int[] a = {1, 2 /* d */,};
```

```java
  int[] a = {
    1, 2 /* d */,
  };
```

GJF's rule: `visitArrayInitializer` forces the break after the `{` only when `hasTrailingToken` finds a `,` at the end position of the last element. That function looks the position up in `getPositionTokenMap`, where a token covers its text and the comments attached to it, before and after. A block comment on the line of the last element is attached to the last token of that element, so the lookup gives that token, not the `,`. A parameter comment such as `/* x= */` is attached to the `,` itself, so for `{a/* x= */ ,}` the lookup gives the `,`. With white space alone between the element and the `,`, the lookup finds nothing, and the next pass, which has no white space there, forces the break.

`array_layout` forces the break whenever the parse has a trailing comma.

Measured at master 77967d28, with `#` for the text between the last element and the `,`, in the initializer of a field, in `g(new int[] {...})`, in `@B({...})` and in `@B(c = {...})`:

| `#` | jeer |
| --- | --- |
| `/* d */` or a block comment of two lines, on the line of the element | differs |
| `/* d */` after a newline, with the `,` on its line | differs |
| `// d` on the line of the element or on its own, `/* d */` on its own line, `/** d */` | agrees |
| `/* x= */` | agrees, except in annotations for an array of two elements of 30 characters, where the oracle does not settle within ten passes |
| nothing, a space, a newline | agrees |

A comment between the `,` and the `}` agrees. So do the arrays laid out as a table, which do not use `hasTrailingToken`. A throwaway change that forces the break only for a `,` at the end of the last element made every differing row agree, and broke the `/* x= */` row, so the comments attached to the `,` have to count.

## Done when
- Each row that differs gives the oracle's output in each of the four places, and each row that agrees still does
- Oracle fixtures of our own in the gjf table cover a block comment before the trailing comma of an array in a field, in an argument and in an annotation, and a parameter comment there, and white-box tests check each answer of the lookup
- The dev corpus still matches every file, and every fixture passes
