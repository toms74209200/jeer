# Read list items with their commas as the parser pairs them

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

The parser holds an argument or initializer list as a first item and a list of (comma, item) pairs. gjf flattens it into `items` and `commas` (`Listed` and `Braced` in `src/gjf/visitor/expressions.rs`) and then looks a comma or an item up by index, returning `Unformatted::Deferred` when the lookup misses: in `arguments` (the tabular pairs and the first comma), in `argument_list`, and in the two braced layouts that visit array and annotation initializers. No parsed input reaches these deferrals: no gjf fixture input or dev corpus file is deferred.

## Done when
- gjf keeps each comma with the item it follows (or a trailing comma as its own case), so no comma or item lookup in those visits can miss, and none of them returns `Unformatted::Deferred`
- Every new function that computes a value has a white-box test per shape
- Every gjf and gjf-reflow fixture and the dev corpus pass
