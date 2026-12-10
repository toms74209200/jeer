# Read explicit lambda parameters through their tied kind

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). After task 168b8b2b, which adds the tied form.

Task 168b8b2b adds `From<&Declarations> for Option<(Kind, &Listed<Explicit>)>` beside `Declarations`' independent `listed` and `kind` fields, and task 168b8b2d replaces them with `listed: Option<(Kind, Listed<Explicit>)>`. gjf reads the old form at one site, which the type change breaks (`cargo check` on a scratch copy of the type change at HEAD 1663529: `no method named iter found for reference &(Explicit, Vec<(Lexeme, Explicit)>)`):
- src/gjf/visitor/lambdas.rs:52-54, the `Parameters::Explicit` arm, `enclosed.listed.iter().flat_map(|(first, rest)| ...)`

gjf's other read of `Declarations`, `enclosed.open` (src/gjf/visitor/expressions.rs:313), does not change, and gjf never reads `kind`.

This task moves the site to the tied form, with no behavior change: `Option::<(_, _)>::from(enclosed.as_ref()).into_iter().flat_map(|(_, (first, rest))| ...)`. Checked on the scratch copy with task 168b8b2b applied: this stage passes `cargo check`, `scripts/lint.sh` and the pre-commit hook, and the old `listed` field keeps a reader in the parser (`From<Lambda> for Tree` in `src/parser/projection.rs`), so it is not left dead.

## Done when
- src/gjf/visitor/lambdas.rs reads explicit lambda parameters only through `From<&Declarations>`, and gjf names neither `Declarations::listed` nor `Declarations::kind`
- Every fixture and the dev corpus pass
