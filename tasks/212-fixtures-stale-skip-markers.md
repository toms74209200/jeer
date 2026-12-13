# Remove the skip markers of fixtures jeer passes

Bounded context: `tests/fixtures/` (no `src` change).

Three gjf fixtures keep a `skip` marker although `scripts/test-fixtures.sh <dir>` passes each of them at 33658f3: `javadoc-markdown-text`, `javadoc-markdown-paragraphs` and `lambda-var-annotated-trailing-dimension-parameter-after-newline`.

## Done when
- No fixture has a `skip` marker, and `scripts/test-fixtures.sh` passes every fixture
