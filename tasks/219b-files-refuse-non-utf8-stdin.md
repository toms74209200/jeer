# Refuse standard input that is not UTF-8

Bounded context: `src/files` (`answer` in `src/files.rs`). Prerequisite: none.

With `--stdin`, jeer replaces each invalid byte with U+FFFD, formats the result and writes it out. An editor that puts the answer in place of its text loses the bytes. A file is refused since task 219, at the place where Spotless refuses it.

## Measured

Standard input against the same bytes as a file, profile gjf. U+FFFD in an answer stands for its bytes EF BF BD.

| Source | Mode | Exit code | Answer for `--stdin` | Answer for a file (exit code 2) |
|---|---|---|---|---|
| `class A {`, `  // ` with 0xFF, `}` | format | 1 | the source with U+FFFD in place of 0xFF | `2:6: Encoding error! Spotless uses UTF-8 by default.` |
| the same | `--check` | 1 | `<stdin>` | the same |
| the same | `--diff` | 3 | `cannot show the changes of <stdin> as a diff: invalid utf-8 sequence of 1 bytes from index 15` | the same |
| the same | `--check --format=json` | 1 | `"status":"changed"` with line 2 | the same, as `"status":"rejected"` |
| `class A {`, `  // ` with 0xFF, no `}` | format | 2 | `1:10: reached end of file while parsing` | `2:6: Encoding error! Spotless uses UTF-8 by default.` |
| `class A {`, `  int a` with 0xFF and `;`, `}` | format | 2 | `2:8: illegal character: '\ufffd'` | `2:8: Encoding error! Spotless uses UTF-8 by default.` |
| `class A {`, `  // ` with a valid U+FFFD, `}` | format | 0 | the source | accepted as well, exit code 0 |

## Design

`answer` reads standard input for every mode. `decoded` in `src/files/source.rs` turns the bytes into a text or a refusal there, before `cli::run` or `cli::judge` is called. `String::as_ref` gives those the bytes they take today and the text that task 219c makes them take, so neither branch touches both contexts.

`Change` then holds its source as a text. `unified` in `src/files/diff.rs` no longer fails, and its message, the argument that only the message needs and the tests of it go.

## Done when
- Standard input with an invalid byte is refused in every mode as a file with the same bytes is, without a file name
- The answer to every other standard input is as before
- `src/files/diff.rs` has no branch for a source that is not UTF-8
