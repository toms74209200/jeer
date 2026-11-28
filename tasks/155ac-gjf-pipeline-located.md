# Place gjf's offset rejections with pipeline's placement

Bounded context: `gjf` (`src/gjf.rs`).

`gjf::located` repeats the offset-to-line-and-column arithmetic of `pipeline::Located::at`, which task 155ab exposes. It places the reflow rejection in `gjf::step` and the cleaned-text rejection in the `in_cleaned` closure of `gjf::format`.

## Done when
- `gjf::step` and `gjf::format` place those rejections with the placement `pipeline` exposes
- `gjf::located` is deleted, and `gjf` keeps no line or column arithmetic of its own
