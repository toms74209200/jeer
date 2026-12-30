# Refuse annotations of a type selected in a record pattern

Bounded context: `parser`. Prerequisite: none. An acceptance difference: jeer formats what the oracle refuses.

`parsePattern` of `JavacParser` (JDK 25) reports each annotated type inside the type of a record pattern. `patterned` in `src/parser/patterns.rs` looks at the annotations of the `TypeOrVoid` only. It does not look at the `TypeRest` behind it, so a type selected from a primitive type or from dimensions keeps its annotations. A target of `instanceof` looks at both, in `src/parser/instanceof.rs`.

The place differs too. `term3` and `term3Rest` place an annotated dimension at its annotation. `bracketsOptCont`, which reads the dimensions behind a primitive type or behind another dimension, places it at the bracket. jeer reports the annotation in both.

Measured at the head of 217z71, the same in the profiles gjf and unused-imports:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { boolean b = o instanceof R(int.@X F(int x)); }` | 1:42 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof R(D[].@X F(int x)); }` | 1:42 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof R(int.F<@X E>(int x)); }` | 1:44 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof R(int.F<E @X []>(int x)); }` | 1:46 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof R(int.F @X [](int x)); }` | 1:44 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof R(int.F[] @X [](int x)); }` | 1:49 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof R(int @X [].F(int x)); }` | 1:45 annotations not allowed on record patterns | 1:42 annotations not allowed on record patterns |
| `class A { boolean b = o instanceof R(S(int.@X F(int x))); }` | 1:44 annotations not allowed on record patterns | accepted |
| `class A { void f() { switch (o) { case int.@X F(int x) -> { } } } }` | 1:44 annotations not allowed on record patterns | accepted |
| `class A { void f() { switch (o) { case D[].@X F(int x) -> { } } } }` | 1:44 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof int.@X F(int x); }` | 1:40 annotations not allowed on record patterns | the same |
| `class A { boolean b = o instanceof D[].@X F(int x); }` | 1:40 annotations not allowed on record patterns | the same |
| `class A { boolean b = o instanceof R(D @X [](int x)); }` | 1:40 annotations not allowed on record patterns | the same |
| `class A { boolean b = o instanceof R(D[] @X [](int x)); }` | 1:45 annotations not allowed on record patterns | 1:42 annotations not allowed on record patterns |
| `class A { boolean b = o instanceof R(D @X [] @Y [](int x)); }` | 1:40 annotations not allowed on record patterns | the same |
| `class A { boolean b = o instanceof R(D @X [] [](int x)); }` | 1:40 annotations not allowed on record patterns | the same |
| `class A { boolean b = o instanceof R(D[][] @X [](int x)); }` | 1:47 annotations not allowed on record patterns | 1:44 annotations not allowed on record patterns |
| `class A { boolean b = o instanceof D[] @X [](int x); }` | 1:43 annotations not allowed on record patterns | 1:40 annotations not allowed on record patterns |
| `class A { boolean b = o instanceof R(D.@X E(int x)); }` | 1:40 annotations not allowed on record patterns | the same |
| `class A { boolean b = o instanceof R(D.@X E.@Y F(int x)); }` | 1:45 annotations not allowed on record patterns | the same |
| `class A { boolean b = o instanceof R(int.@X F.@Y G(int x)); }` | 1:47 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof R(int.@X F<@Y E>(int x)); }` | 1:42 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof R(D<@X E>.@Y F(int x)); }` | 1:46 annotations not allowed on record patterns | the same |
| `class A { boolean b = o instanceof R(int.@X F c); }` | accepted | the same |
| `class A { boolean b = o instanceof R(int.F(int x)); }` | accepted | the same |

## Done when
- Every row is reported as the oracle does in both profiles, pinned by small tests, with an oracle fixture
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
