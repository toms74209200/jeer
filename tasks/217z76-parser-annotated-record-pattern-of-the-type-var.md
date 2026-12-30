# Accept annotations of the type `var` in a record pattern

Bounded context: `parser`. Prerequisite: none. An acceptance difference: jeer refuses what the oracle accepts with the profile unused-imports.

`parsePattern` of `JavacParser` (JDK 25) drops the type of a pattern when its first token is the name `var`. It reports each annotated type inside the type of a record pattern, but nothing is left of a dropped type. `patterned` in `src/parser/patterns.rs` reports the annotations of such a type too. A target of `instanceof` is read before `parsePattern` gets it, so its type is not dropped and the oracle reports it.

Measured at the head of 217z18. The profile gjf refuses each source: google-java-format has no type to write.

| source | oracle, unused-imports | oracle, gjf | jeer, both |
| --- | --- | --- | --- |
| `class A { boolean b = o instanceof R(var @X [](int x)); }` | accepted | expected token: 'var'; generated ( instead | 1:42 annotations not allowed on record patterns |
| `class A { boolean b = o instanceof R(var @X []()); }` | accepted | expected token: 'var'; generated ( instead | 1:42 annotations not allowed on record patterns |
| `class A { boolean b = o instanceof R(var<@X D>(int x)); }` | accepted | expected token: 'var'; generated ( instead | 1:42 annotations not allowed on record patterns |
| `class A { boolean b = o instanceof R(var.@X D(int x)); }` | accepted | expected token: 'var'; generated ( instead | 1:42 annotations not allowed on record patterns |
| `class A { boolean b = o instanceof R(var[] @X [](int x)); }` | accepted | expected token: 'var'; generated ( instead | 1:44 annotations not allowed on record patterns |
| `class A { boolean b = o instanceof R(S(var @X [](int x))); }` | accepted | expected token: 'var'; generated ( instead | 1:44 annotations not allowed on record patterns |
| `class A { void f() { switch (o) { case var @X [](int x) -> { } } } }` | accepted | expected token: 'var'; generated ( instead | 1:44 annotations not allowed on record patterns |
| `class A { boolean b = o instanceof R(var[](int x)); }` | accepted | expected token: 'var'; generated ( instead | the same in each profile |
| `class A { boolean b = o instanceof R(@X var(int x)); }` | 1:38 annotations not allowed on record patterns | the same | the same |
| `class A { boolean b = o instanceof R(a.@X var(int x)); }` | 1:40 annotations not allowed on record patterns | the same | the same |
| `class A { boolean b = o instanceof var @X [](int x); }` | 1:40 annotations not allowed on record patterns | the same | the same |

## Done when
- Every row is answered as the oracle does in both profiles, pinned by small tests, with an oracle fixture
- The import of an annotation on such a type is removed, as the walk of a pattern does today
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
