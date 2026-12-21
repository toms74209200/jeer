# Carry the text between Spotless's runs as a Java String does

Bounded context: `pipeline` (`src/pipeline.rs`). Depends on no task.

Spotless runs its steps on a Java String, which can hold a lone UTF-16 surrogate, and keeps it between its runs (`padded_cell`); only the final write turns it into `?`. jeer runs every step and `padded_cell` on a Rust `str`, which cannot hold one, so task 213a3b's decoding of a fence info has nowhere to put it. Task 213a3 asked gjf and pipeline to change at once, and stopped for that reason. The mistake was the design, not the task: the text type belongs to `pipeline` alone, and a step context can move to it on its own only if pipeline wraps the steps (composition, layout policy) instead of each context changing its signature in the same diff. This task makes that wrapper. Task 213a3b then has gjf yield the surrogate without a pipeline edit.

Pipeline gains a text type of its own (`Text`, the UTF-16 units of a Java String). `padded_cell`, `settle` and the composition of a profile's steps run on `Text`. The final output writes each unpaired surrogate as `?`. `Profile::pipeline` keeps its `&str` to `String` signature, so `files` and `cli` do not change. Pipeline takes each step through a trait it owns, with a method from `&Text` to `Result<Text, Rejection>`. A blanket implementation for every `Fn(&str) -> Result<String, Rejection>` wraps the steps that stay on `str` (the `steps` context, the lexer and CST roundtrips, `gjf::step`). The wiring in `SpotlessStep::step` stays `Box::new(...)` for each of them, so in task 213a3b `gjf::step` can return a gjf type that implements the trait itself, and no pipeline line changes. The two implementations do not overlap: `Fn` is a fundamental trait and the gjf type is local, so coherence accepts both (checked with rustc on a scratch file: a `Vec<Box<dyn _>>` holding a closure and a local struct compiles).

The wrapper is lossless, through a view pipeline exposes as its API (e.g. `pipeline::View`). A view of a `Text` picks a block of 2048 private-use code points, none of which occurs in the text, and maps each surrogate value to its own code point in that block. So every lone surrogate has a placeholder, including one a step yields later. The view gives:
- the text as a `String` with each lone surrogate replaced by its placeholder
- the placeholder of a surrogate value (`placeholder`), which the view's own conversions call
- the way back from such a `String` to a `Text`

The blanket implementation hands the `str` step the view's `String` and maps the step's output back through the same view. It turns a step's `Position::Offset` into a line and column of the text it was given. A `str` step therefore keeps a surrogate that an earlier step or run produced: in the gjf profile, `steps::line_endings` runs before gjf on every run. How a text that holds a code point in every such block is handled is the worker's choice, covered by a test. Each public item of the view is read in production in this task, by the blanket implementation and by the fenced arm below. `Text` exposes its units as a public field, so task 213a3b can build one holding a surrogate without a constructor that has no production caller here. `pipeline::Step` and `compose` stay on `str` for gjf's internal use (`unused_imports::remove`, `imports::reorder`).

The fenced arm of `Spotless::steps` (`Fence::ToggleOffOn`) composes the chosen steps on `Text`, not with `compose`. `steps::toggle::preserving` still takes a `str` function. Pipeline builds the view of the whole input and hands `preserving` the view's `String`. The function it gives `preserving` maps each unfenced `str` part back to `Text` through that view, runs the composed `Text` steps, and maps the result to `str` through the same view, so a surrogate a step yields gets a placeholder too. Pipeline then maps `preserving`'s output back to `Text`. A lone surrogate produced inside the fence by a `Text` step, such as task 213a3b's gjf step, therefore survives, and so does one in the fenced-off part. The `steps` context does not change.

## Done when
- `padded_cell` and a profile's steps run on `Text`, and a profile's output writes an unpaired surrogate as `?`
- Small tests in `src/pipeline.rs` show the following, with a test step that implements the trait on `Text` and yields a lone surrogate:
  - `padded_cell` keeps the surrogate between runs, and compares and picks the canonical form on UTF-16 units
  - a `str` step wrapped by the blanket implementation keeps the surrogate where it leaves the surrounding text unchanged
  - under `Fence::ToggleOffOn`, a test step on `Text` that yields a lone surrogate outside a `spotless:off`/`spotless:on` region keeps it. A lone surrogate inside the region also stays, and the output writes both as `?`
  - the view maps a text with lone surrogates to a `String` and back to the same `Text`, and gives the same placeholder for a surrogate whether or not it occurs in the text
  - the final output writes the surrogate as `?`
- No production line outside `src/pipeline.rs` changes, and every fixture and the dev corpus pass unchanged
