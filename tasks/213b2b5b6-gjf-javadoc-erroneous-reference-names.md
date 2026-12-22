# Take no names from a Javadoc reference that javac finds erroneous

Bounded context: `gjf` (`src/gjf/unused_imports.rs`, `src/gjf/unused_imports/`). Depends on task 213b2b5b5.

Since task 213b2b5b4 `references` (`src/gjf/unused_imports/references.rs`) takes the names of a `///` comment's tags from the signatures that the scan of `doc_comment_parser` accepts. A `/** */` comment has no such scan: `doc_text` finds its tags and `reference` reads their names from the text, whether or not javac accepts the signature or the tag that holds it. In the unused-imports profile, `import a.B;` then `/** {@link #a(@B int)} */` or `/** @throws B() */` above a class is formatted by the oracle without the import, while jeer keeps it.

The control flow of javac's `DocCommentParser` for a traditional comment differs from the one for markdown in its content: HTML elements, attributes and comments, and entities are read, while backslashes, code spans and markdown lines are not. Its tag readers are the same, so the scan reads both kinds of comment with one set of tag readers. If the content of a traditional comment is too large for one branch, the task is sliced.

javac's `ReferenceParser` decodes the text it is given once more. So `import a.B;` then `/** {@link \u005cu0042} */` above a class keeps the import in the oracle: the comment decodes to `\u0042`, and the parser reads it as `B`. jeer removes the import. The scan of a `///` comment already reads such a reference as the oracle does.

## Done when
- The names of a `/** */` comment's tags come only from signatures the scan accepts in tags that are not erroneous, and `doc_text` is gone
- Oracle fixtures of our own in the unused-imports table cover `/** {@link #a(@B int)} */`, `/** @throws B() */`, an erroneous tag that holds a valid reference (`/** {@value B#X x} */`), the twice escaped reference above, and an inline tag inside an HTML attribute and inside an HTML comment, and small tests check each arm
