# Take standard input as a text in cli

Bounded context: `src/cli.rs`. Prerequisite: none.

`judge` and `run` in `src/cli.rs` take bytes and decode them with `String::from_utf8_lossy`. `answer` in `src/files.rs` refuses standard input that is not UTF-8 before it calls them, so no byte is ever replaced there and the decoding has nothing left to do. `answer` passes `source.as_ref()`, which gives the bytes today and the text once they take a `&str`.

## Done when
- `judge` and `run` take a `&str`, and `src/cli.rs` decodes nothing
- No test gives `src/cli.rs` a source that is not UTF-8
- The answer to every standard input is as before
