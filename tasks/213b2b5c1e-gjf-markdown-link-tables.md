# Read the markdown links per table cell

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on no open task.

The JDK adds commonmark-java's tables extension, whose cells the inline parser reads one by one. The block parser that the unused import step shares with the javadoc formatter (`src/gjf/javadoc/markdown.rs`) reads where a table starts and ends, with the rule of each release (0.22 of the JDK wants a header paragraph of one line, 0.29 of google-java-format takes the last line of any), and `texts` hands on each of its rows as one text. In the unused-imports profile, with `import a.B;` and the comment above a class, the oracle keeps the import and jeer removes it for:
- `` /// | ` | [B] ` | `` then `/// |---|---|`, and the same row after `/// | a | b |` and `/// |---|---|`: no code span crosses a cell
- `/// | a | b |`, `/// |---|---|`, then `/// | ![x | ][B] |`, `/// | [x | ]([B]) |`, `/// | <a b=" | [B]"> |` or `/// | <!-- | [B] --> |`: neither an image, a link nor raw HTML crosses a cell. jeer kept it before it read images, destinations and raw HTML, by two errors that cancelled out

The oracle removes it and jeer keeps it for:
- `/// | a |`, `/// |---|`, then `/// | x | [B] |`: a row's cells past the header's columns are dropped

Both remove it for `` /// | ` | [B] ` | `` then `/// |---|` (fewer delimiters than header cells make no table), and both keep it for `/// | a |`, `/// |---|`, then `/// | [x\|y][B] |` (the escaped `|` stays in its cell), and for `/// | a | b |`, `/// |---|---|`, then `/// | [x](y | [B]) |` or `/// | [x][C | [B] |`.

## Done when
- The links are looked for in each cell `TableBlockParser` hands to the inline parser
- Oracle fixtures of our own in the unused-imports table cover the inputs above, and small tests check each arm of the cell split
