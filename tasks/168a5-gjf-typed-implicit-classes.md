# Format an implicit class's members from the typed tree

Bounded context: `gjf` (`src/gjf/`). Part of task 168a.

A compilation unit whose top level holds methods and fields (an implicit class, as in the dev corpus's InstanceMain.java) still hands those members to the `Node` method and field visits. Visit them from their types through the typed declaration visits tasks 168a1 to 168a4 ported, so the calls and creations in their bodies are reached from their own types.

## Done when
- An implicit class's methods and fields are visited from their types, with no deferral
- Every fixture and the dev corpus pass
