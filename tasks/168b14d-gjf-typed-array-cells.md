# Lay out array initializers from their typed elements

Bounded context: `gjf` (`src/gjf/visitor/expressions.rs`, `arrays.rs`, `annotations.rs`). After task 168b14c2, which sizes typed items.

`array_layout` takes the element nodes of an array initializer or of an annotation's element value array: `node_cell` reads each element's column, `node_length` its length (the count of nested initializer elements) and `expression_kind` its kind from the node's kind and tokens, and a row opens at zero indent when its first element's node is an initializer, an element value array or an array creation. The typed tree already gives argument cells through `parallel_kind` and `row_length`.

## Done when
- `array_layout` takes the typed elements of the initializer or element value array, and the cell, length, kind and row indent of each come from its type, reusing the typed kinds that `arguments` reads
- `node_cell`, `node_length` and `expression_kind` are removed, and their white-box tests read the typed elements
- `span`, left with no caller, is removed, and `array_layout` sizes its elements from their types
- Every fixture and the dev corpus pass
