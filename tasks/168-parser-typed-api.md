# Hand the typed tree to the other contexts

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). Depends on tasks 167h to 167j.

After task 167, `parse` reads everything through the combinators and projects the result into the `Node` tree that gjf, steps and pipeline read. This task makes the typed tree what `parse` returns, and the projection into `Node` a function of the parser's API, per construct, which `Node::from(&unit)` applies to the whole tree; gjf, steps and pipeline already read it (tasks 167h to 167j), so the `tree` field goes, and tasks 168a to 168c call the per-construct projection where they still hand a construct to code reading `Node` until tasks 168a to 168e move each of them onto the typed tree and the last one removes it.

A field the other contexts do not read yet is dead code (the dead-code policy, `-D dead_code`), and a change to the parser's API cannot land with its callers' change under the one-context rule; so the parser first adds `From<&Unit> for Node` (a trait impl, which dead code does not flag), the callers move onto it in tasks 167h to 167j, and this task changes only what it projects.

## Done when
- `parse` returns the typed tree, `Node::from(&unit)` projects it into `Node`, and `Unit` has no `tree` field; every fixture and the dev corpus pass as before
