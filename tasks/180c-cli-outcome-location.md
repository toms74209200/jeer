# Give the location of a rejection as a value

Bounded context: `cli` (`src/cli.rs`, `src/cli/`). Depends on task 180a.

`cli::Outcome::Rejected` holds the finished message, with the line and the column melted into the text. The JSON report of `files` needs them as numbers, so for `--stdin --check --format=json` it does not run `cli` but reads the arguments and judges the input itself. The two ways to read the arguments of `--stdin` give different messages for some errors.

The outcome holds the location and the message of a rejection apart, and the text is put together where the response is written. What jeer prints does not change.

## Done when
- `cli::Outcome` gives the location of a rejection, or that it has none, as a value, and nothing outside `cli` changes but what the compiler asks for
- Every message and exit code is the same as before
