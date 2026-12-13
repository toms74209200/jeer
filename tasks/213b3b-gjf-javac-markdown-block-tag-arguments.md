# Run javac's line start update through the `///` block tags that read a reference, a string or a word

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b3a.

`@exception`, `@throws`, `@uses` and `@provides` run `skipWhitespace`, read a reference with `reference(MEMBER_DISALLOWED)` (task 213b2b5a) and then their content with `blockContent`. `@see` runs `skipWhitespace` and then reads a quoted string followed by an `@` or the end (`quotedString`), HTML from a `<` (`blockContent`), or from an identifier start or `#` a reference with `reference(MEMBER_OPTIONAL)` and its description (`blockContent`); otherwise it throws `dc.no.content` or `dc.unexpected.content`. `@spec` runs `skipWhitespace`, reads a URL with `inlineWord`, throws `dc.no.url` when there is none, runs `skipWhitespace`, reads its title with `blockContent` and throws `dc.no.title` when it is blank. When a tag parser throws, `blockTag` reads the content with `blockContent` from where the parser stopped. In the unused-imports profile, `/// @throws #a -\ta` above a class, `/// @see "a" -\ta` and `/// @spec u -\ta` are rejected with `removeUnusedImports(java.lang.StringIndexOutOfBoundsException) Range [4, 3) out of bounds for length 3 (...)` at `LINE_UNDEFINED`, while `/// @throws #a -\tab` is kept.

A signature whose verdict needs `JavacParser` stays with task 213b2b5b: the scan still stops there, as it stops at such a signature in an inline tag.

## Done when
- The scan reads these tags as their parsers do, runs `update` where their content starts, including after each throw, and stops only at a signature whose verdict needs `JavacParser`
- Oracle fixtures of our own in the unused-imports table cover a list marker line after each tag's arguments, after each `@see` form and after each throw, on both sides, and small tests check each arm
