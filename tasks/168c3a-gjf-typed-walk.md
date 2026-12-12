# Share the cleanups' descent of the typed tree

Bounded context: `gjf` (`src/gjf/cleanups.rs`, `src/gjf/cleanups/`). After task 168c2.

`Requested` (`src/gjf/cleanups/requested.rs`) descends every construct of the typed tree, from the compilation unit through members, statements, lambdas, anonymous class bodies and expressions, and emits the cleanups' requests at the few constructs it reads (empty members and statements, annotation arguments, class type segments, lambda parameters). The string reflow of task 168c3b needs the same descent to reach every expression, but reads other constructs (operations, operands and the operations a declared head continues into). Copying the descent would duplicate about 1500 lines, so the descent moves out of the cleanups first: one walk of the typed tree, generic over what a reader finds, where each reader states only the constructs it reads and the walk descends through the rest.

## Done when
- The typed tree's descent is written once, in a gjf module of its own, and the cleanups' requests are one reader of it that states only the constructs it reads
- The walk lets a reader take over an operation, an operand and a declared head's continuation (`Operated`) and descend into what it leaves, as task 168c3b needs
- `ast_cleanups` returns what it returns today: its white-box tests pass unchanged, and each hook the walk offers is pinned by a white-box test over its shapes
- Every gjf fixture and the dev corpus pass
