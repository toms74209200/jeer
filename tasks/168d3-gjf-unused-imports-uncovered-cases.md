# Pin the unused-import cases only the removed steps copy tested

Bounded context: `gjf` (`src/gjf/unused_imports.rs`). Prerequisites: none.

Task 168d2 replaced `steps::unused_imports` with a re-export of `gjf::unused_imports::remove` and removed the copy's white-box tests. Some cases were covered only by those tests, and no gjf test or fixture covers them now:
- An import named like a label (`outer:`), a lambda parameter (`x ->`) or a method name (`void Node()`) is removed.
- An import matching an enum `case FOO ->` label, or an annotation element name (`@B(value = 1)`), is kept.
- `<T>f();` is rejected.
- A Markdown doc reference (`/// [Doc]`) keeps its import.
- `@see` inside `<a href="x@see B">`, and `@see "B"`, keep no import; `{@link B}` inside `<a title=...>` keeps it.
- `import java.lang.String;` is removed; `import java.lang.annotation.Retention;` is kept.

## Done when
- Each case above is checked against the oracle first, and a case GJF does not agree with is dropped
- Each remaining case is pinned in `src/gjf/unused_imports.rs`'s white-box tests, or by an oracle fixture where GJF's output is the claim
- A case jeer gets wrong is fixed in gjf as GJF does it, and every fixture and the dev corpus pass
