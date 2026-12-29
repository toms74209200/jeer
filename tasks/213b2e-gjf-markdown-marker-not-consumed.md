# Reject a markdown comment whose list marker GJF does not consume

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/visitor.rs`, `src/gjf/javadoc/lexer.rs`).

GJF's lexer consumes the text of each markdown token at the position the parser gave it. When the text there is another one, it throws `VerifyException` with the message `Did not consume markdown token: ` and the token. This happens for list items behind a tab: their markers are looked for at a start plus a marker indent counted in columns, so two items of one line get positions that overlap.

`State::insert` in the lexer finds this (it returns `None`), but `lex` maps it to `Refused::Unbalanced`, the answer for contexts left open, which keeps the comment as written. javac then reads the kept comment and may throw another error.

## Measured

With the profile gjf at bcbda10a9. `<LF>` stands for a line feed, `<TAB>` for a tab. Each comment stands above `class A {}`.

| comment | oracle | jeer |
| --- | --- | --- |
| `/// 10.  a<LF>///      <TAB>- - ` (a space at the end) | Did not consume markdown token: ListItemOpenTag[value=- ] (...) | accepted |
| `/// 10.  a<LF>///      <TAB>- -  b` | Did not consume markdown token: ListItemOpenTag[value=- ] (...) | accepted |
| `/// 10.  a<LF>///      <TAB>- 1. ` (a space at the end) | Did not consume markdown token: ListItemOpenTag[value=1. ] (...) | accepted |
| `/// 10.  a<LF>///      <TAB>- -` | Did not consume markdown token: ListItemOpenTag[value=-] (...) | accepted |
| `/// 10.  a<LF>///      <TAB>- -<LF>///   >` | Did not consume markdown token: ListItemOpenTag[value=- (...) | accepted |
| `/// 10.  a<LF>///      <TAB>- - b` | Did not consume markdown token: ListItemOpenTag[value=- ] (...) | javac's doc comment parser does not terminate on this list marker |
| `/// 10.  a<LF>///      <TAB>- - b<LF>///      <TAB>c\|d` | Did not consume markdown token: ListItemOpenTag[value=- ] (...) | Range [8, 5) out of bounds for length 5 (...) |
| `/// - - a<LF>///  <TAB>- -<LF>///   1. <LF>///      <TAB>-` | start (...) | com.google.common.base.VerifyException (...) |
| `/// 10.  a<LF>///      <TAB>- 1.x` | com.google.common.base.VerifyException (...) | the same |
| `/// - - a<LF>///      -` | Range [7, 5) out of bounds for length 5 (...) | the same |

In 8,498 generated `///` comments with list markers behind tabs, 36 differ, 28 of them in acceptance. Only a `ListItemOpenTag` was seen in the message. In the row with `start`, the marker is looked for past the end of the text, and the matcher's region throws.

## Done when
- Each row gives the oracle's result, pinned by small tests
- An oracle fixture of our own in the gjf table covers a bullet and a number that GJF does not consume
