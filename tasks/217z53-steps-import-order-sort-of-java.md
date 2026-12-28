# Sort imports with the steps of Java's list sort

Bounded context: `steps` (`src/steps/import_order.rs`). Prerequisite: none.

Spotless puts a wildcard import in front of every import that starts with the text before its `*`, and compares all other pairs by their UTF-16 units. That is no total order. A `$`, a space and the other characters below `*` make cycles: `a.*` is before `a.$B`, `a.$B` is before `a.$C.*`, and `a.$C.*` is before `a.*`. The result then depends on the steps of the sort. Spotless uses `List.sort` of Java. jeer uses `sort_by` of Rust, which takes other steps and may panic on such an order.

Measured with the profile import-order at master 825f1b77e. Every source is one import per line in the order given, then `class C { }`:

| imports | oracle | jeer |
| --- | --- | --- |
| `a.*`, `a.$B`, `a.$C.*` | the source | the same |
| `a.*`, `a.$C.*`, `a.$B` | `a.$B`, `a.$C.*`, `a.*` | `a.$C.*`, `a.*`, `a.$B` |
| `a.$B`, `a.*`, `a.$C.*` | `a.$C.*`, `a.*`, `a.$B` | `a.*`, `a.$B`, `a.$C.*` |
| `a.$B`, `a.$C.*`, `a.*` | the source | the same |
| `a.$C.*`, `a.*`, `a.$B` | the source | the same |
| `a.$C.*`, `a.$B`, `a.*` | `a.*`, `a.$B`, `a.$C.*` | `a.$B`, `a.$C.*`, `a.*` |
| `a.*`, `a.$O.*`, `a.$H.*`, `a.$N`, `a.$Q.*`, `a.$M`, `a.$J.*`, `a.$E`, `a.$D`, `a.$L.*`, `a.$C.*`, `a.$O`, `a.$G.*`, `a.$F`, `a.$F.*`, `a.$P.*`, `a.$G`, `a.$B.*`, `a.$B`, `a.$E.*`, `a.$D.*` | `a.$B` first, `a.*` last, sorted | `internal error: panicked`: the comparison is no total order |

With 32 imports or more, Java merges runs and can refuse the file: `java.lang.IllegalArgumentException: Comparison method violates its general contract!` That was measured with 32 names made of `a.`, a number of spaces, and `*`, `b`, `*b` or nothing. Fewer than 32 imports go through a binary insertion sort behind the first run, which never refuses.

Read `java.util.TimSort` and `ImportSorterImpl` of the pinned Spotless before the change. Port the steps of the sort, the merges with their galloping and the refusal included. The order of imports without such a cycle does not change.

## Done when
- Every row comes out as the oracle's, pinned by small tests and by an oracle fixture in the import-order table
- Generated lists of 2 to 200 imports with cycles come out as the oracle's, its refusals included, and none makes jeer panic
- No generated source and no fixture that agrees with the oracle today differs
- The dev corpus still matches every file, and every fixture passes
