# Carry the text between Spotless's runs as a Java String does

Bounded context: `pipeline` (`src/pipeline.rs`). Depends on no task.

Spotless runs its steps on a Java String, which can hold a lone UTF-16 surrogate, and keeps it between its runs (`padded_cell`); only the final write turns it into `?`. jeer runs every step and `padded_cell` on a Rust `str`, which cannot hold one, so task 213a3b's decoding of a fence info has nowhere to put it. Task 213a3 asked gjf and pipeline to change at once, and stopped for that reason. The mistake was the design, not the task: the text type belongs to `pipeline` alone, and a step context can move to it on its own only if pipeline wraps the steps (composition, layout policy) instead of each context changing its signature in the same diff. This task makes that wrapper. Task 213a3b then has gjf yield the surrogate without a pipeline edit.

Pipeline gains a text type of its own (`Text`, the UTF-16 units of a Java String). `padded_cell`, `settle` and the composition of a profile's steps run on `Text`. The final output writes each unpaired surrogate as `?`. `Profile::pipeline` keeps its `&str` to `String` signature, so `files` and `cli` do not change. Pipeline takes each step through a trait it owns, with a method from `&Text` to `Result<Text, Rejection>`. A blanket implementation for every `Fn(&str) -> Result<String, Rejection>` wraps the steps that stay on `str` (the `steps` context, the lexer and CST roundtrips, `gjf::step`). The wiring in `SpotlessStep::step` stays `Box::new(...)` for each of them, so in task 213a3b `gjf::step` can return a gjf type that implements the trait itself, and no pipeline line changes. The two implementations do not overlap: `Fn` is a fundamental trait and the gjf type is local, so coherence accepts both (checked with rustc on a scratch file: a `Vec<Box<dyn _>>` holding a closure and a local struct compiles).

The wrapper is lossless. It hands the `str` step each lone surrogate as a private-use code point that does not occur in the text, maps them back in the step's output, and turns a step's `Position::Offset` into a line and column of the text it was given. A `str` step therefore keeps a surrogate that an earlier step or run produced: in the gjf profile, `steps::line_endings` runs before gjf on every run. `Text` exposes its units as a public field, so task 213a3b can build one holding a surrogate without a constructor that has no production caller here. `pipeline::Step` and `compose` stay on `str` for gjf's internal use (`unused_imports::remove`, `imports::reorder`).

## Done when
- `padded_cell` and a profile's steps run on `Text`, and a profile's output writes an unpaired surrogate as `?`
- Small tests in `src/pipeline.rs` show the following, with a test step that implements the trait on `Text` and yields a lone surrogate:
  - `padded_cell` keeps the surrogate between runs, and compares and picks the canonical form on UTF-16 units
  - a `str` step wrapped by the blanket implementation keeps the surrogate where it leaves the surrounding text unchanged
  - the final output writes the surrogate as `?`
- No production line outside `src/pipeline.rs` changes, and every fixture and the dev corpus pass unchanged
