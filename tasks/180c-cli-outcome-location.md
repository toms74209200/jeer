# Give the judgement of stdin as a value

Bounded context: `cli` (`src/cli.rs`, `src/cli/`). Depends on task 180a.

`cli::run` ends in an `Outcome`, whose `Rejected` holds the finished message, with the line and the column melted into the text. The JSON report of `files` needs them as numbers, so for `--stdin --check --format=json` it does not run `cli` but reads the arguments and judges the input itself. The two ways to read the arguments of `--stdin` give different messages for some errors.

`cli` gets a public function that judges the input and gives the result as a value: unchanged, changed with the text, or rejected with its location, or none, and its message apart. `cli::run` is its production reader and puts the `Outcome` together from it. `Outcome` stays as it is, since `files` builds and matches it, so no other context changes. Task 180d reads the new function from `files`.

## Done when
- The judgement of an input is a value from which `cli::run` makes its outcome, and only `cli` changes
- Every message and exit code is the same as before
- Small tests cover the judgement of an unchanged and a changed input, and of a rejection with and without a location
