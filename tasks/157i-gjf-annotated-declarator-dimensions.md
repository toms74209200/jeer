# Format an annotated dimension of a declaration as google-java-format does

Bounded context: `gjf` (`src/gjf/`).

google-java-format's maybeAddDims writes a dimension's annotations with `breakToFill(" ")` and the `[` after them with another (JavaInputAstVisitor 3919-3948), where jeer's declare_one defers a dimension with annotations (`dimensions` takes only `[` and `]`) and so returns the input unchanged. Found in task 155cnen, oracle against jeer, in a method body:
- `r = (var a\n @A []) -> {};`: the oracle joins it to `(var a @A [])` against jeer keeping the line break (`lambda-var-annotated-trailing-dimension-parameter-after-newline`, skipped)

## Done when
- The fixture above loses its skip marker and passes, and oracle fixtures for a field, a local and a parameter with an annotated dimension before and after the name, added in a fixtures task first, pass
- jeer's declare_one writes an annotated dimension as maybeAddDims does
