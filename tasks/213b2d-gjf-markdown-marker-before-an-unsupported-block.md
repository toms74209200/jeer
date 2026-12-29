# Check a list marker before the unsupported block behind it

Bounded context: `gjf` (`src/gjf/javadoc/markdown.rs`).

GJF parses the whole comment first and then visits the nodes from the outside in. A list item whose marker is not found at its start plus its marker indent, counted in columns, makes it throw `VerifyException`. An indented code block, a thematic break or a link reference definition only makes it keep the comment as written. The first of them in the order of the visit decides.

`markdown::parse` stops at the unsupported block as soon as it reads it (`block_start`, `add_line`). The markers of the items opened on the same line are checked after that, in `add_source_spans`, so a marker past a tab with such a block behind it goes unnoticed and the comment is kept.

## Measured

With the profile gjf at 9ce5b77d3 and with bullets followed by a tab read. `<LF>` stands for a line feed, `<TAB>` for a tab. Each comment stands above `class A {}`.

| comment | oracle | jeer |
| --- | --- | --- |
| `/// ><TAB>-     abc` | com.google.common.base.VerifyException (...) | accepted |
| `/// ><TAB>- [a]: b` | com.google.common.base.VerifyException (...) | accepted |
| `/// ><TAB>- ***` | com.google.common.base.VerifyException (...) | accepted |
| `/// ><TAB>- - ***` | com.google.common.base.VerifyException (...) | accepted |
| `/// - a<LF>///  <TAB>-     b` | com.google.common.base.VerifyException (...) | accepted |
| `/// - a<LF>///   <TAB>-<TAB> <TAB>ab` | com.google.common.base.VerifyException (...) | Range [8, 6) out of bounds for length 6 (...) |
| `/// ><TAB>-<LF>/// ><TAB>- ***` | com.google.common.base.VerifyException (...) | the same |
| `///     x<LF>/// ><TAB>- b` | accepted | the same |
| `/// ***<LF>/// ><TAB>- b` | accepted | the same |
| `/// ><TAB>10)     abc` (the check finds `0)`) | accepted | the same |
| `/// > -     abc` | accepted | the same |

In 8,473 generated `///` comments with bullets, numbers and tabs, 32 differ this way.

## Done when
- Each row gives the oracle's result, pinned by small tests
- An oracle fixture of our own in the gjf table covers each kind of unsupported block behind such a marker
