# Refuse the annotations of a cast to a type selected after dimensions as the oracle does

Bounded context: `gjf`. Prerequisite: none.

google-java-format drops the annotations in front of the type of a cast when a name is selected behind the dimensions of that type, and refuses the source with `did not generate token "@"` at the first of them. jeer formats the source. It is an acceptance error of the profile gjf; the profile unused-imports accepts these sources in both.

## Measured

At the head of 217z47 with the profile gjf, the same at master 149c11eef.

| source | oracle | jeer |
| --- | --- | --- |
| `class A { Object o = (@X C[].x) c; }` | 1:26 did not generate token "@" | accepted |
| `class A { Object o = (@X int[].x) c; }` | 1:26 did not generate token "@" | accepted |
| `class A { Object o = (@X int[].x[]) c; }` | 1:26 did not generate token "@" | accepted |
| `class A { Object o = (@X C[].@Y x) c; }` | 1:26 did not generate token "@" | accepted |
| `class A { Object o = (@X a.C[].x) c; }` | 1:26 did not generate token "@" | accepted |
| `class A { Object o = (@X C[].x & B) c; }` | 1:26 did not generate token "@" | accepted |
| `class A { Object o = (B & @X C[].x) c; }` | 1:30 did not generate token "@" | accepted |
| `class A { Object o = (@X C[].x) (c) -> 1; }` | 1:26 did not generate token "@" | accepted |
| `class A { boolean b = c instanceof @X C[].x; }` | 1:39 did not generate token "@" | the same |
| `class A { Object o = (C[].x) c; }` | accepted | the same |
| `class A { Object o = (a.@X C[].x) c; }` | accepted | the same |
| `class A { Object o = (C @X [].x) c; }` | accepted | the same |
| `class A { Object o = (@X C[]) c; }` | accepted | the same |
| `class A { Object o = (@X int.x) c; }` | accepted | the same |
| `class A { Object o = (@X C.x) c; }` | accepted | the same |
| `class A { void f(@X C[].x c) { } }` | accepted | the same |
| `class A { Object o = (@X C[].x c) -> 1; }` | accepted | the same |

Seen once among 3,000 generated sources with annotated types in casts.

## Done when
- Every row is refused or formatted as the oracle does, pinned by small tests, with an oracle fixture
- No generated source that agrees with the oracle today differs
- The dev corpus still matches every file, and every fixture passes
