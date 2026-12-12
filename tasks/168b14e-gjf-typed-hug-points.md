# Key a hugged lambda by its type

Bounded context: `gjf` (`src/gjf/visitor/expressions.rs`, `lambdas.rs`).

A call's lone lambda argument is hugged through `hug_points` and `not_huggable`, keyed by the address of the lambda's `Node`: `arguments` and `do_not_hug` insert the key from `Lone::Lambda`'s node, and `typed_lambda` removes it with its own node's address.

## Done when
- `hug_points` and `not_huggable` are keyed by the typed lambda, and `Lone::Lambda` and `Hugged::Lambda` carry no `Node`
- Every fixture and the dev corpus pass
