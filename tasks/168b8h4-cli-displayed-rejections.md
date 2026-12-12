# Print a rejection through its display

Bounded context: `cli` (`src/cli.rs`). After task 168b8h2, which displays a located rejection.

`cli::run` prints `jeer: {line}:{column}: {message}` from `Located`'s fields. It prints `jeer: {rejection}` through `Located`'s `Display` instead, so task 168b8h5 can give `Located` a line-less case without a cli edit. The output does not change.

## Done when
- The cli reads no field of `Located`, and its output for every rejection is unchanged
- Every fixture and the dev corpus pass
