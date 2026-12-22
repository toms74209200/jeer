# Read the markdown links per table cell

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2b5c1b.

The JDK adds commonmark-java's tables extension, whose `TableBlockParser` comes before the core block starts. A line of delimiters after a one-line paragraph with a `|` turns it into a table, whose cells the inline parser reads one by one. In the unused-imports profile, with `import a.B;` and the comment above a class, the oracle keeps the import and jeer removes it for:
- `` /// | ` | [B] ` | `` then `/// |---|---|`, and the same row after `/// | a | b |` and `/// |---|---|`: no code span crosses a cell

The oracle removes it and jeer keeps it for:
- `/// | a |`, `/// |---|`, then `/// | x | [B] |`: a row's cells past the header's columns are dropped
- `/// | a |`, `/// |---|`, then `///     [B]`: a line without a `|` ends the table, so this is an indented code block

Both remove it for `` /// | ` | [B] ` | `` then `/// |---|` (fewer delimiters than header cells make no table), and both keep it for `/// | a |`, `/// |---|`, then `/// | [x\|y][B] |` (the escaped `|` stays in its cell).

## Done when
- A table starts, continues and ends as `TableBlockParser` does it, and the links are looked for in each cell it hands to the inline parser
- Oracle fixtures of our own in the unused-imports table cover the inputs above, and small tests check each arm of the delimiter line and the cell split
