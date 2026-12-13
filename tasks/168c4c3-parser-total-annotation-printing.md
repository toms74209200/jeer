# Print every annotation argument without a failure

Bounded context: `parser` (`src/parser/`). After tasks 168c4c1 and 168c4c2.

After tasks 168c4c1 and 168c4c2, the printer in `src/parser/pretty.rs` gives up (`Unprinted`) only on shapes that no printed input holds: an annotated statement head (`Operand::AnnotatedName`), which only a statement's first operand gives, and a declared lambda parameter without its name, if the parser builds none. The printer's functions are shared by an annotation (`Printing`) and by the type tree of an annotated `instanceof` (`Tree`, `Tailed`, `Continuing`), whose `Unprinted` `src/parser/instanceof.rs` turns into `illegal start of expression`.

## Done when
- The printing of an annotation returns a `String`, not a `Result`: every arm prints as javac's Pretty does (an annotated select as `x.@B Y`, a missing name as `<error>`), an arm that no parsed input reaches is guarded by a white-box test of its printing, and `Tree`, `Tailed` and `Continuing` convert without a failure, so `src/parser/instanceof.rs` has no `Unprinted` arm
- `Printing` implements `Display` through that total printing, and its `TryFrom` is written through `Display`, so the new form has a production reader in this task; gjf still binds the `TryFrom` until task 168c4e, and task 168c4f removes it
- Every fixture and the dev corpus pass
