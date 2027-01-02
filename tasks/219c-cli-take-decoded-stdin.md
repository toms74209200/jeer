# Take standard input as a text in cli

Bounded context: `src/cli.rs`. Prerequisite: 219b.

`judge` and `run` in `src/cli.rs` take bytes and decode them with `String::from_utf8_lossy`. Once task 219b refuses standard input that is not UTF-8 before it calls them, no byte is ever replaced there and the decoding has nothing left to do.

## Done when
- `judge` and `run` take a `&str`, and `src/cli.rs` decodes nothing
- No test gives `src/cli.rs` a source that is not UTF-8
- The answer to every standard input is as before
