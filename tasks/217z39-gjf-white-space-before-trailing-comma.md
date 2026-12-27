# Break an array initializer only where GJF sees its trailing comma

Bounded context: `gjf`. Do this before the other tasks: accepted sources are formatted differently.

`JavaInputAstVisitor.visitArrayInitializer` (GJF 2.0.0) forces the breaks of an initializer that ends with a comma. `hasTrailingToken` asks `getPositionTokenMap()` for the token at the end position of the last element. With white space between that element and the comma no token is found there, so GJF does not force the breaks. jeer forces them whenever the comma is there.

Measured with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { int[] a = {1 , }; }` | `int[] a = {1,};` on one line | broken behind `{` and in front of `}` |
| `class A { int[] a = {1, 2 ,}; }` | `int[] a = {1, 2,};` | broken |
| the same with a line break in front of the last `,` | `int[] a = {1, 2,};` | broken |
| `class A { int[] a = new int[] {1 ,}; }` | `int[] a = new int[] {1,};` | broken |
| `class A { int[][] a = {{1 }, {2 } , }; }` | `int[][] a = {{1}, {2},};` | broken |
| `@X({1 ,}) class A { }` | `@X({1,})` | broken |
| `class A { Object[] a = {f(1) , }; }` | `Object[] a = {f(1),};` | broken |
| `class A { int[] a = {1, 2 /* c */,}; }` | | the same |
| `class A { int[] a = {1,}; }` | broken | the same |
| `enum E { A, B , }` | | the same |

`getPositionTokenMap` counts what belongs to a token besides its text, such as the comment in the third row from the end, so port the ranges of that map, not a test for a space. Add rows for line comments, for comments on either side of a space, and for an initializer that does not fit on one line or is laid out by rows. Look at the other lookup of that map in the same class (`JavaInputAstVisitor.java`, line 4124) for the same difference.

GJF's result is formatted differently by a second run, as the comma then follows the element. That is the oracle's behaviour and is reproduced.

## Done when
- Every row is formatted as the oracle does, pinned by fixtures from the oracle and by small tests
- Generated initializers with white space and comments around the commas, in annotations too, agree with the oracle, and nothing that agrees today differs
- Accepted sources are not formatted more slowly
- The dev corpus still matches every file, and every fixture passes
