# Size arguments and binary operands from their typed tokens

Bounded context: `gjf` (`src/gjf/visitor.rs`, `src/gjf/visitor/`). After task 168b14c1.

`short_items` decides whether a list breaks in fill or unified mode by measuring each item with `actual_size`, which walks the item's `Node` to its first and last token (`span`) and adds the comments around them. `argument_list` (`expressions.rs`) gives it the nodes of a call's arguments, the binary operations (`operators.rs`) the nodes of their operands, and `array_layout` the nodes of an array's elements. The typed tree gives an item's first token (`operation_start`, `side_start`) but not its last: an expression ends in a lambda's body, a switch's brace, a creator's arguments, body, dimensions or initializer, a cast's or prefix's operand, a postfix operator, a selector, a conditional's or assignment's last operand, or an instanceof's type or pattern.

## Done when
- A typed function gives an expression's last token, pinned by a white-box test per shape it ends in
- `actual_size` takes token offsets, not a `Node`, and `short_items` takes the offsets of the items it sizes: arguments and binary operands read them from their types, and `array_layout` reads its elements' from `span` until task 168b14d
- Every fixture and the dev corpus pass
