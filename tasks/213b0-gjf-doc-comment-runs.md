# Take a declaration's `///` doc comment as javac attaches it

Bounded context: `gjf` (`src/gjf/unused_imports.rs`).

javac ends a run of `///` lines at a blank line, as at another comment, and attaches only the last doc comment before a declaration. `Used::documented` in jeer's unused import removal merges `///` runs across a blank line, so it reads references from a run javac does not attach: for `import a.B;`, `/// [B]`, a blank line, `/// x` and `class A {}`, the unused-imports oracle removes the import, and jeer keeps it.

## Done when
- `Used::documented` ends a `///` run at a blank line, and reads only the last doc comment before a declaration
- An oracle fixture of our own in the unused-imports table covers the case above with the import removed, and a run broken by a blank line keeps an import its last run references
