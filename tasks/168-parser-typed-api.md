# Hand the typed tree to the other contexts

Bounded context: `parser` (`src/parser.rs`, `src/parser/`), with each caller's one-line change (see below).

After task 167, `parse` reads everything through the combinators and projects the result into the `Node` tree that gjf, steps and pipeline read. This task makes the typed tree what `parse` returns, and the projection into `Node` a function of the parser's API, per construct, which `Unit::tree()` applies to the whole tree; gjf, steps and pipeline call `Unit::tree()` in place of the `tree` field, and tasks 168a to 168c call the per-construct projection where they still hand a construct to code reading `Node` until tasks 168a to 168e move each of them onto the typed tree and the last one removes it.

A field the other contexts do not read yet is dead code (the dead-code policy, `-D dead_code`), and a change to the parser's API cannot land without its callers' change, which the one-context rule puts in another task; so this task changes the callers' `unit.tree` to `unit.tree()` with it, and that exception is raised with `shampoo ask` in the task's PR.

## Done when
- `parse` returns the typed tree, `Unit::tree()` projects it into `Node`, and gjf, steps and pipeline call it; every fixture and the dev corpus pass as before
- The exception to the one-context rule is recorded through `shampoo ask`
