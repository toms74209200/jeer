# Accept a signature where a reference's member is disallowed or required

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2b5b2.

After task 213b3c, the split of `MEMBER_DISALLOWED` and `MEMBER_REQUIRED` (`member_disallowed`, `member_required`) returns `Split<Infallible>`, so `{@inheritDoc}`, `{@value}`, `@serialField` and the reference block tags (`@exception`, `@throws`, `@uses`, `@provides`) act only on `Reference::Absent` and the scan stops at every other signature. This task gives these modes the verdict of task 213b2b5b2 for each part, an accepted signature where `ReferenceParser` accepts one, and adds each tag's arm for it.

After a valid signature, `{@inheritDoc}` and `{@value}` run `skipWhitespace`, and when the next character is not `}` they throw `dc.unexpected.content`: `{@inheritDoc}` after skipping the rest with `inlineText` and the `}` that ends it, `{@value}` after one `nextChar`; the body's content loop resumes there, without `update` over what was skipped. In the unused-imports profile, `/// {@inheritDoc a b}` then `/// -\ta` and `/// {@value #a b` then `/// -\ta` are rejected with `removeUnusedImports(java.lang.StringIndexOutOfBoundsException) Range [4, 3) out of bounds for length 3 (...)` at `LINE_UNDEFINED`, while `/// {@inheritDoc a -\t}`, `/// {@inheritDoc a b` then `/// -\t}`, and `/// {@value #a` then `/// -\t}` are kept.

For `@serialField` the arm is javac's check after the field type: when the character after a valid type is whitespace, it runs `skipWhitespace` and reads the description with `blockContent`. In the unused-imports profile, `/// @serialField a b -\ta` above a class is rejected with the message above, while `/// @serialField a b -\tab` is kept.

## Done when
- `member_disallowed` and `member_required` decide a signature as `ReferenceParser` does and return no `Split::Unported`, so the scan no longer stops at a reference
- After a valid signature, `{@inheritDoc}` and `{@value}` skip unexpected content as javac does before the content loop resumes, and `@serialField` and the reference block tags read their content as javac does
- Oracle fixtures of our own in the unused-imports table cover a list marker line after a valid and an invalid signature in each of these tags, and after a valid signature followed by unexpected content in `{@inheritDoc}` and `{@value}`, and small tests check each arm
