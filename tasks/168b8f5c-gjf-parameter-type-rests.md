# Visit the type rests of record components and formal parameters

Bounded context: `gjf` (`src/gjf/`). Last of the staged tasks 168b8f5a-168b8f5c, after task 168b8f5b, whose parser accepts the cases listed there; until this task jeer refuses them with its token check (`expected token: '.'; generated a instead`).

gjf reads a parameter's and a component's type with its rest, as it reads a pattern's: `Formal.ty` (src/gjf/visitor/declarations.rs) becomes `DeclaredType::selected(ty, rest)`, built in `From<&Parameter>` and `From<&Component>`, which drop the `..` task 168b8f5a added, and `typed_parameter` keeps its arms for a type with no rest (`DeclaredType::Selected(DeclaredHead::Type(_))`) and `void`, and visits any other through `typed_type_or_void` before its `OPEN_PLUS_FOUR`. On the scratch copy this cut formatted every accepted case of task 168b8f5b as the oracle does.

## Done when
- `jeer --stdin --profile gjf` formats each case task 168b8f5b accepts as the oracle does, from an oracle fixture added in a fixtures commit first, skipped; the new arm is run by a small test
- Every fixture and the dev corpus pass
