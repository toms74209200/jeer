# Run javac's line start update past the `///` inline tags read as plain text

Bounded context: `gjf` (`src/gjf/unused_imports/`).

After task 213b2a, the scan of a `///` doc comment stops at its first inline tag (`{@` and a tag name) without rejecting. javac's `inlineTag` reads the tag name with `readTagName` and picks the tag's parser. `{@code}` and `{@literal}`, a tag name javac does not know, a block tag name used inline (`{@see ...}`) and `{@docRoot}` are read with `inlineText` alone, which matches nested braces up to the unmatched `}` and reads on across line breaks without calling `Markdown.update`; an unterminated tag reads to the comment's end. In the unused-imports profile, `/// {@code` then `/// -\ta}` and `/// {@foo a` then `/// -\t}` above a class are kept, while `/// {@code x}` then `/// -\ta` is rejected with `removeUnusedImports(java.lang.StringIndexOutOfBoundsException) Range [4, 3) out of bounds for length 3 (...)` at `LINE_UNDEFINED`, as the line after the tag is a line start of the body.

The other inline tags are tasks 213b2b2 to 213b2b5: the scan still stops at the first of them without rejecting.

## Done when
- The scan reads these tags as `inlineTag` and `inlineText` do, with javac's tag name and identifier start characters, and goes on past them with `update` at the body's next line starts
- Oracle fixtures of our own in the unused-imports table cover a list marker line inside such a tag, after it, and inside an unterminated one, and small tests check each reader's arms
