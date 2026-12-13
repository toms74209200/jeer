# Run javac's line start update past the `///` snippet and system property tags

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2b1.

`{@snippet}` reads its attributes with `tagAttrs` (quoted values read on across line breaks) and its body after `:` with `inlineText`, and `{@systemProperty}` reads its name with `readSystemPropertyName`; none of them calls `Markdown.update`. Where they throw a `ParseException` (no `:` or `}` after the attributes, content after the `:` on its line, content after the property name), `inlineTag` returns an erroneous tree and the body's content loop resumes where the tag parser stopped, so the rest of the tag is read as body text with `update` at its line starts. In the unused-imports profile, `/// {@snippet :` then `/// -\t}` above a class is kept.

## Done when
- The scan reads these tags as their parsers do, resumes the body where javac's parser stops on success and on each `ParseException`, and goes on past them
- Oracle fixtures of our own in the unused-imports table cover a list marker line inside and after each tag, on its success and its error paths, and small tests check each arm
