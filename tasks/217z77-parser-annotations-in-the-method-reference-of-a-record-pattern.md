# Refuse annotations in the method reference of a record pattern

Bounded context: `parser`. Prerequisite: none. An acceptance difference: jeer formats what the oracle refuses.

`parsePattern` of `JavacParser` (JDK 25) scans the whole type of a record pattern with a `TreeScanner` and reports each annotated type. A target of `instanceof` can be a method reference with selectors and operators behind it. The scanner then visits every type in this expression: type arguments, creators, casts, targets of `instanceof`, parameters of lambdas and the types in class bodies. `TypeTestTarget` in `src/parser/instanceof.rs` looks at the type before the `::` only, and leaves out `referenced`.

An annotation in front of a parameter or a field belongs to its modifiers, so it is not reported.

Measured at the head of 217z75, the same in the profiles gjf and unused-imports:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { boolean b = o instanceof B<T>[]::<@X E>m(); }` | 1:45 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof B<T>[]::<E, F @X []>m(int x); }` | 1:50 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof B<T>[]::<E[] @X []>m(int x); }` | 1:52 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof B<@X T>[]::<@Y E>m(); }` | 1:38 annotations not allowed on record patterns | the same |
| `class A { boolean b = o instanceof B<T>[]::m[new @X E()](); }` | 1:50 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof B<T>[]::m[new E<@X F>()](); }` | 1:52 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof B<T>[]::m[(@X E) c](); }` | 1:47 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof B<T>[]::m[c instanceof @X E ? 1 : 2](); }` | 1:59 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof B<T>[]::m[c instanceof D @X [] ? 1 : 2](); }` | 1:61 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof B<T>[]::m.<@X E>f().g::n(); }` | 1:47 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof B<T>[]::m.new @X E()(); }` | 1:50 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof B<T>[]::m.new @X E()::n(); }` | 1:50 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof B<T>[]::m[D @X []::n](); }` | 1:48 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof B<T>[]::m[g((D @X [] y) -> 1)](); }` | 1:51 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof B<T>[]::m[g((@X D y) -> 1)](); }` | accepted | the same |
| `class A { boolean b = o instanceof B<T>[]::m + c instanceof @X D (); }` | 1:61 annotations not allowed on record patterns | the same |
| `class A { boolean b = o instanceof B<T>[]::m + new @X D()::n(); }` | 1:52 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof B<T>[]::<E>m(); }` | accepted | the same |
| `class A { boolean b = o instanceof B<T>[]::<@X E>m; }` | accepted | the same |
| `class A { boolean b = o instanceof B<T>[]::<@X E>m c; }` | accepted | the same |
| `class A { boolean b = o instanceof B<T>[]::m[new E() { @X D c; }](); }` | accepted | the same |
| `class A { boolean b = o instanceof B<T>[]::m[new E() { D @X [] c; }](); }` | 1:58 annotations not allowed on record patterns | accepted |
| `class A { boolean b = o instanceof @Y B<T>[]::<@X E>m(); }` | 1:36 annotations not allowed on record patterns | the same |

## Done when
- Every row is answered as the oracle does in both profiles, pinned by small tests, with an oracle fixture
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
