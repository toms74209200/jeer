# Read the name and the dimensions of a parameter or a record component through one view

Bounded context: `parser` (`src/parser/declarations.rs`, `src/parser/type_declarations.rs`).

javac reads the name of a parameter and of a record component with the same rule, `variableDeclaratorId`: a name, then the dimensions of `bracketsOpt`. For a record component it refuses only a `[` right after the name, so `record A(int a @X []) {}` is accepted. jeer refuses it, because `Component` has no place for dimensions.

The parser and `gjf` both have to change, one context at a time, and the order matters. A throwaway change that let the parser accept the form first, with `gjf` unchanged, gave a wrong output: from `import a.X; record A(int a @X []) {}` the profile `unused-imports` removed the import, since the walk of `gjf` did not see the annotation. So `gjf` must read the dimensions before the parser accepts them:

1. this task adds a borrowed view of the parser, with no behavior change
2. `217z11b-gjf-declarator-id-view.md` moves `gjf` to the view
3. `217z11c-parser-record-component-dimensions.md` reads the dimensions of a component

This task adds to the parser a view that holds the name and a slice of the dimensions, named after javac's rule, with a conversion from `&Component`, whose dimensions are the empty slice that `gjf` writes itself today (`From<&Component> for Formal` in `src/gjf/visitor/declarations.rs`). One projection of the view into pieces replaces the two that end `From<FormalParameters> for Piece` and `From<RecordHeader> for Piece`, so that the view has a production reader from the start and a parameter reaches its dimensions.

## Done when
- The projections of a parameter and of a record component read the name and the dimensions only through the view, with no behavior change
- White-box tests cover the view of a component, and the projection with no, plain and annotated dimensions
- `gjf` is untouched, every fixture passes and the dev corpus still matches every file
