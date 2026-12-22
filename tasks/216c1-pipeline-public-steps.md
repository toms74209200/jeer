# Let another context run a list of Spotless steps

Bounded context: `pipeline` (`src/pipeline.rs`).

A configuration selects steps that no named profile lists together, so `files` has to hand `pipeline` a step list of its own (task 216c2). `Spotless`, `SpotlessStep` and `Fence` are private, and the only way to run them is `Profile::pipeline`. This task opens them, with the named profiles as their production reader:
- `Spotless`, `SpotlessStep` and `Fence` are public and comparable, with the fence and the ordered steps as public fields
- `Spotless` has a public `pipeline`, and `Profile::pipeline` runs each Spotless profile through it; the roundtrip profiles keep their own steps and share the convergence and the text conversion with it
- The google-java-format step carries `reflow_long_strings` itself and builds `gjf::Options` where it is turned into a step, so no type of `gjf` reaches `files` and `gjf` is unchanged

The variants of `Profile` stay as they are: over 250 test cases of `src/gjf.rs` name them. `Profile::pipeline` then returns one boxed function type for its arms, which clippy asks to name with a `type` alias.

## Done when
- `Spotless` can be built and run from outside `pipeline`, and every Spotless profile runs through the same function
- Only `src/pipeline.rs` changes in production code, with no item that lacks a production reader
- Small tests cover `Spotless::pipeline` with and without the fence, and two steps in both orders where the order changes the output
- Every fixture and the dev corpus pass
