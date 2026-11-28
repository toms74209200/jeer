# Expose pipeline's placement of an offset rejection

Bounded context: `pipeline` (`src/pipeline.rs`).

`pipeline::Located::at` turns a `Position::Offset` into a line and column of a text, and it is private. `gjf::located` repeats the same arithmetic for the offsets gjf places against a text other than its step's input: the reflow rejection in `gjf::step` (task 155aa) and the cleaned-text rejection in `gjf::format`. `gjf::located` clamps the offset to the text's length; `Located::at` slices `&text[..offset]` without clamping.

## Done when
- `pipeline` exposes the offset-to-line-and-column placement (`Located::at`, or a constructor that takes the text and the offset), and it clamps the offset to the text's length
- A small test covers an offset past the end of the text
