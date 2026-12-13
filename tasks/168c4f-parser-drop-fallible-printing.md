# Remove the fallible conversion of an annotation's printing

Bounded context: `parser` (`src/parser/`). After task 168c4e.

Task 168c4c3 makes an annotation's printing total and adds `Display` for `Printing`, and task 168c4e moves gjf to it. `Printing`'s `TryFrom` is then read by no context outside the parser; a trait impl is not flagged as dead code, so it stays until this task removes it in the parser alone.

## Done when
- `Printing` has no `TryFrom`, and the parser's own tests read its `Display`; no gjf file changes
- Every fixture and the dev corpus pass
