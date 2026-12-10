# Tie an explicit lambda parameter list to its kind

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). After task 168b8b2c, the last gjf reader of the untied fields.

Task 168b8b2b adds the tied form of explicit lambda parameters, `From<&Declarations> for Option<(Kind, &Listed<Explicit>)>`, and task 168b8b2c moves gjf to it. This task removes the old form: `Declarations` (`src/parser/lambdas.rs`) holds `listed: Option<(Kind, Listed<Explicit>)>` and no `kind` field, so a list without a kind, or a kind without a list, cannot be built. The `From` impl's body becomes `declarations.listed.as_ref().map(|(kind, listed)| (*kind, listed))`, and it stays, read by the printer and by gjf.

Checked on the scratch copy of HEAD 1663529 with tasks 168b8b2b and 168b8b2c applied: the type change breaks only parser sites, and with them fixed this stage passes `cargo check`, `scripts/lint.sh` and the pre-commit hook:
- src/parser/lambdas.rs, the two `Declarations` constructors in the explicit parameters' rule: `Classified::Empty` gives `listed: None`, `Classified::Uniform(kind)` gives `listed: listed.map(|listed| (kind, listed))`
- src/parser/projection.rs, `From<Lambda> for Tree`: `listed: Some((_, listed))`

It breaks no gjf site. `cargo check` on a scratch copy is run again before this task is taken, and any gjf site it breaks becomes a gjf task sorted before it.

## Done when
- `Declarations` holds `listed: Option<(Kind, Listed<Explicit>)>` and no `kind` field, with no behavior change
- docs/design.md §7.1 still names the `From` impl, and no longer the `kind` field if it names it
- Every fixture and the dev corpus pass
