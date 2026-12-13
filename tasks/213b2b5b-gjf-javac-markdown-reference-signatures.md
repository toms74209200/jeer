# Decide a `///` reference signature as `ReferenceParser` does

Bounded contexts: `parser` (`src/parser/`) and `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2b5a. This task spans two contexts; see below.

After task 213b2b5a the scan stops at a reference whose verdict needs `JavacParser`: `ReferenceParser` parses a module with `qualident(false)`, a type with `parseType()`, a member with `ident()`, and the parameters, after replacing `...` with `[]`, with `parseType()` each followed by an optional identifier and separated by commas. A part is valid when it reads to EOF without a diagnostic; otherwise `ReferenceParser` throws at the offending token (a lexer error, a keyword or `_` where an identifier is expected, a restricted type name such as `var` where `parseType` disallows it, a token no type starts with), and for parameters holding a type annotation it throws `dc.ref.annotations.not.allowed` after an error-free parse. A type may hold type arguments with wildcards, array brackets and annotations whose element values are expressions. Then `(` must be closed by a `)` that ends the signature. In the unused-imports profile, `/// {@link A -\t}` above a class is rejected with `removeUnusedImports(java.lang.StringIndexOutOfBoundsException) Range [4, 3) out of bounds for length 3 (...)` at `LINE_UNDEFINED`, while `/// {@link 1 -\t}` is kept.

After a valid signature, `{@inheritDoc}` and `{@value}` run `skipWhitespace`, and when the next character is not `}` they throw `dc.unexpected.content`: `{@inheritDoc}` after skipping the rest with `inlineText` and the `}` that ends it, `{@value}` after one `nextChar`; the body's content loop resumes there, without `update` over what was skipped. After task 213b2b5a `Reference` has no variant for a valid signature in these two tags' modes, since the split alone accepts one only in `MEMBER_OPTIONAL`; this task adds the arm. In the unused-imports profile, `/// {@inheritDoc a b}` then `/// -\ta` and `/// {@value #a b` then `/// -\ta` are rejected with the message above, while `/// {@inheritDoc a -\t}`, `/// {@inheritDoc a b` then `/// -\t}`, and `/// {@value #a` then `/// -\t}` are kept.

## Done when
- The scan decides a signature's validity as `ReferenceParser` does in each of its modes, runs `update` in the label after a valid one, and resumes after the signature of an invalid one
- The scan no longer stops at an inline tag
- After a valid signature, `{@inheritDoc}` and `{@value}` skip unexpected content as javac does before the content loop resumes
- Oracle fixtures of our own in the unused-imports table cover a list marker line in a label after a valid and an invalid signature for each part (module, type, member, parameters), on both sides, and after a valid signature followed by unexpected content in `{@inheritDoc}` and `{@value}`, and small tests check each arm

## Cannot pass on its own
The verdict is javac's type, name and expression grammar with its diagnostics, which `parser` holds and exposes only through `parser::parse` of a whole compilation unit; porting it again into `gjf` would duplicate it. The worker states it and stops before touching both contexts unless the owner rules on it.
