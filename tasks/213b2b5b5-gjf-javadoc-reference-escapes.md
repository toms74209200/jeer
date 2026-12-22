# Read the references of a Javadoc comment with escapes decoded

Bounded context: `gjf` (`src/gjf/unused_imports.rs`, `src/gjf/unused_imports/`). Depends on task 213b2b5b2.

javac reads a `/** */` comment through its unicode reader, so the doc comment text it scans holds each unicode escape decoded once. Since task 213b2b5b2, `Used::documented` (`src/gjf/unused_imports.rs`) decodes the lines of a `///` comment, but still passes a Javadoc comment's raw source text to `references`. In the unused-imports profile, `import a.B;` then `/** {@link \u0042} */` above a class is kept by the oracle, while jeer removes the import because it reads `\u0042` and not `B`.

## Done when
- The references of a `/** */` comment are read from its text with each unicode escape decoded once, as for a `///` comment, through the decoded text the walk already has
- An oracle fixture of our own in the unused-imports table covers the input above, and one with an escaped backslash before `u0042` (`\\u0042`), whose decoded text is not `B`, and a small test checks the decoded reference
