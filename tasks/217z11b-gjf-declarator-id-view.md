# Read the name of a record component through the parser's view

Bounded context: `gjf` (`src/gjf/visitor/declarations.rs`, `src/gjf/walk.rs`). After `217z11a-parser-declarator-id-view.md`, which adds the view.

`gjf` reads a record component at two places, and neither knows of dimensions:

- `From<&Component> for Formal` in `src/gjf/visitor/declarations.rs` takes `component.name` and writes `dimensions: &[]`
- `Walk for Component` in `src/gjf/walk.rs` walks the modifiers, the type and the annotations before the ellipsis. The unused imports are found by this walk, so an annotation it misses costs its import

Both read the view instead: the first its name and its dimensions, the second the annotations of its dimensions, as `Walk for Parameter` does. There is no behavior change, as the view of a component has no dimensions until `217z11c-parser-record-component-dimensions.md`. The layout needs nothing else: a throwaway change with all three tasks gave the oracle's output for every accepted row of the table in that task.

## Done when
- `gjf` names no `Component::name` and writes no empty dimensions for a component, and its walk reads the dimensions of the view
- Every fixture passes and the dev corpus still matches every file
