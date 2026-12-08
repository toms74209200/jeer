# Print integral literals from the parser's value

Bounded context: `gjf` (`src/gjf/`). Found by the review of task 168b4e1.

`integral` (`src/gjf/visitor/pretty.rs`) reads an integer literal's spelling again to print it in GJF's AssertionError of a call on an annotated segment, with its own copy of the parser's rules (drop `_`, split the `l` suffix, find the radix) and a fallback that turns an unreadable digit into 0. Once task 168b4e5 carries the value and its width in `Head::Literal` and `Head::Negative`, print from them and delete `integral`, its `Integral` struct and the fallback.

## Done when
- `integral` and `Integral` are gone from `src/gjf/visitor/pretty.rs`; integer and negative literals print from the parser's value and width
- Every fixture and the dev corpus pass
