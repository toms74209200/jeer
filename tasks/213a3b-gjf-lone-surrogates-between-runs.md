# Keep a fence info's lone surrogate between Spotless's runs

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). Depends on tasks 213a3a and 213c.

A fence info's numeric entity can decode to a lone UTF-16 surrogate. Java's String keeps it between Spotless's runs, and only the final write turns it into `?`. gjf's step returns a Rust `String`, so `fence_info` (`src/gjf/javadoc/markdown.rs`) collapses the runs into one. Where the collapse cannot match the oracle, it stops with `Stop::NotPorted`:
- a backslash before the surrogate: the oracle writes `/// ```a&#92;&#xDE00;b` as `/// ```a\?b`. On its next run the String holds a backslash before the surrogate, which is not an escape. A `str` holds `\?`, and the next run decodes that to `?`. GJF itself writes `/// ```a?b` for `/// ```a\?b`, so a fixture of it fails the idempotency check and keeps a skip marker; a pipeline test pins the output instead
- an entity that keeps decoding for 10 runs or more (`&#xDE00;` followed by `&` and ten `amp;`): every run changes the String, so Spotless's PaddedCell gives up and keeps the source. jeer can only count the runs in `fence_info` (`SPOTLESS_RUNS`, a copy of `pipeline`'s `MAX_CYCLE`)

Since task 213a3a, pipeline carries a `Text` that holds a lone surrogate between runs and writes it as `?` at the end. It takes each step through its trait, with a blanket implementation for `str` steps. `gjf::step` now returns a gjf type that implements that trait on `Text` itself. The wiring line in `src/pipeline.rs` (`Box::new(gjf::step(options))`) does not change. gjf decodes a fence info once per run, as GJF does, and leaves an undecoded entity for the next run. A decoded lone surrogate goes into the output's `Text`, and `padded_cell` counts the runs. gjf reads a `Text` holding a surrogate through pipeline's view from task 213a3a. The lexer and parser get the view's `String`, in which each lone surrogate is a private-use placeholder; javac also reads it as an opaque character inside a comment. A lone surrogate that `fence_info` decodes is written as the view's `placeholder` for it, and gjf maps its output `String` back to `Text` through the same view. gjf writes no mapping of its own.

## Done when
- The gjf step decodes a fence info once per run as GJF does and yields a lone surrogate in its `Text` through pipeline's view, with no surrogate-to-placeholder mapping of its own, and `SPOTLESS_RUNS` is gone
- Oracle fixtures of our own cover both cases above, and jeer gives their expected output (the first through a pipeline test in `src/pipeline.rs`'s `#[cfg(test)]` module)
- `markdown::parse` returns no `Option`, and `Stop::NotPorted` and the visitor's `Unformatted::Deferred` for a markdown comment are gone
- No production line outside `src/gjf.rs` and `src/gjf/` changes
