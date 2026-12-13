# Run javac's line start update through the `///` block tags whose content follows the name

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2b5a.

javac's body content loop stops at an `@` at a line start, and `blockTags` then reads block tags while the current character is `@`. `blockTag` reads the tag name as `inlineTag` does. An unknown tag, `@author`, `@deprecated`, `@hidden`, `@return`, `@serial`, `@serialData`, `@since` and `@version` read their content with `blockContent`, which skips spaces and tabs and runs `content(BODY)`, calling `Markdown.update` in the middle of the line and at each line start inside it; so does an `@` that no identifier start follows, from the character after the `@`. A tag that javac reads only inline (`@code`, `@docRoot`, `@index`, `@inheritDoc`, `@link`, `@linkplain`, `@literal`, `@snippet`, `@summary`, `@systemProperty`, `@value`) gives an erroneous tree without reading on, so `blockTags` ends unless an `@` follows the name. In the unused-imports profile, `/// @foo -\ta` above a class, `/// @since x` then `/// -\ta`, `/// @ -\ta` and `/// @code@foo -\ta` are rejected with `removeUnusedImports(java.lang.StringIndexOutOfBoundsException) Range [4, 3) out of bounds for length 3 (...)` at `LINE_UNDEFINED`, while `/// @code -\ta`, `/// @code` then `/// @bar -\ta`, and `/// @1 -\ta` are kept. In the gjf profile GJF first writes `/// @foo -\ta` as `/// @foo - a`, which javac reads without throwing.

The tags that read arguments before their content (`@exception`, `@throws`, `@uses`, `@provides`, `@see`, `@spec`, `@param`, `@serialField`) are left to tasks 213b3b and 213b3c: the scan still stops at them, as it stops at every block tag now.

## Done when
- The scan reads the block tags after the body as `blockTags` does, runs `update` where each of these tags' content starts and at each line start inside it, and ends where `blockTags` ends after a tag read only inline
- The scan stops at a block tag only for the tags that read arguments
- Oracle fixtures of our own in the unused-imports table cover a list marker line after an unknown tag, after a known tag of each content reader, after an `@` without a tag name, and after a tag read only inline with and without an `@` after its name, on both sides, and small tests check each arm
