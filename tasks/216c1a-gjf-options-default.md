# Drop the default of the gjf options

Bounded context: `gjf` (`src/gjf.rs`). Depends on task 216c1.

Since task 216c1 `pipeline` builds `gjf::Options` from the field of its google-java-format step, and nothing calls `gjf::Options::default()` any more. That task changes `pipeline` only, so the derive is left to this one.

## Done when
- `gjf::Options` no longer derives `Default`, and nothing else changes
