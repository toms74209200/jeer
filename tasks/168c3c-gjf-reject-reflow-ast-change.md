# Reject a string reflow that would change the AST

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/reflow.rs`). After task 168c3b, which finds long literals for the reflow in the typed tree.

google-java-format's StringWrapper reparses the reflowed source and, when its tree differs from the input's, fails with "Something has gone terribly wrong. We planned to make the below formatting change, but have aborted because it would unexpectedly change the AST." jeer has no such check: `reflow_strings` only reparses the wrapped text. The oracle (gjf-reflow profile) rejects these inputs, where jeer either wraps the literal or leaves it unwrapped:

- (a) A long literal that is the receiver of a method reference or an index: `y = "<long>"::length;` and `y = "<long>"[0];`. jeer leaves them unwrapped.
- (b) A `+` chain that continues a method reference read as an instanceof type, inside a comparison: `x = a instanceof B<T>[]::m + "<long>" == c;` and `x = a instanceof B<T>[]::m == c + "<long>";`. jeer wraps the literal.
- (c) A long literal on the right of `==`: `boolean s = a == "<long>";`. jeer wraps the literal.

Here `<long>` is a literal that still passes the column limit after formatting.

## Done when
- jeer rejects each case above as google-java-format does, by porting its check, not by a branch per shape
- Each case is pinned by a gjf-reflow `expected.error` fixture made by scripts/generate-fixture.sh
- Every gjf and gjf-reflow fixture and the dev corpus pass
