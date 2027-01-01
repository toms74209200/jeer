# Read the end mark of a markdown comment that ends in an escape

Bounded context: `gjf` (`src/gjf/unused_imports/doc_comment_parser.rs`). Depends on no open task.

`DocCommentParser.content` of the JDK reads a backslash in a markdown comment as three characters: the backslash, the character behind it, and one more as content. When the comment ends right behind the escape, that third character is the end mark (U+001A) the JDK keeps behind its buffer, and the text handed to commonmark-java ends with it. `Markdown::character` stops at the end of the comment instead. A control character directly behind a link destination leaves no definition. In the unused-imports profile, with `import a.B;` and the comment above a class, the oracle keeps the import and jeer removes it for:
- `/// [B]: x\)`, `/// [B]: x\a`, `/// [B]: x\` and `/// [B]: \)`
- `/// [B]: x\)` in a block quote, in a list item, behind `/// @since `, or behind another paragraph
- `/// [B]`, a blank `///` line, then `/// [B]: x\)`: jeer kept it before it looked a label up in the definitions, by two errors that cancelled out

Both remove it for `/// [B]: x\)` when a blank `///` line, a space, or a line `/// @since y` follows, and for `/// [B]: x\)y` and `/// [B]: <x\)>`. Both keep it for `/// [B]: <x>\)` and `/// [B]\)`.

## Done when
- The text of a markdown comment that ends in an escape ends with the character the JDK reads there
- Oracle fixtures of our own in the unused-imports table cover the inputs above, and small tests check each arm
