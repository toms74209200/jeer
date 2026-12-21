# Take no names from a reference that javac finds erroneous

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2b5b3.

`references` (`src/gjf/unused_imports/references.rs`) takes the names of a `{@link}`, `{@linkplain}`, `{@value}`, `@see`, `@throws` or `@exception` signature by its own reading of the text, whether or not javac's doc comment parser accepts that signature. javac keeps an erroneous reference as an erroneous tree, so GJF counts none of its names as used. In the unused-imports profile, `import a.B;` then `/// {@link #a(A{}class/**/Y/**/extends/**/B) -\t}` above a class is formatted by the oracle without the import, while jeer keeps it: the signature ends at `}` inside its parentheses, so javac throws `dc.unterminated.signature` and the label is not scanned, but `references` still reads `B`. The same holds for `/// {@link #a(@B int)}`, where `ReferenceParser` throws `dc.ref.annotations.not.allowed`.

After task 213b2b5b3 the scan of `doc_comment_parser` decides every signature as javac does. `references` reads only the signatures that the scan accepts, and the way it learns them is a type of `gjf`'s own.

## Done when
- No name of a signature that javac finds erroneous (an unterminated signature, or one `ReferenceParser` throws on in any part) is counted as used
- Oracle fixtures of our own in the unused-imports table cover the two inputs above and one erroneous signature in each tag `references` reads, next to a valid one whose import is kept, and small tests check each arm
