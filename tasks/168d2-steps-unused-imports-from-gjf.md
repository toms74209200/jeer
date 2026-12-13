# Name gjf's unused-import removal in steps

Bounded context: `steps` (`src/steps/`). After task 168d1, which ports removeUnusedImports into gjf on the typed tree.

Spotless's removeUnusedImports step calls google-java-format's `RemoveUnusedImports`. After task 168d1 gjf has that class on the typed tree, while `steps::unused_imports` still walks `Node` with a copy of the same logic, read only by the pipeline's unused-imports profile. This task removes the copy: `steps::unused_imports::apply` names gjf's removal through a re-export, not a function that only forwards, so the profile keeps naming its step and no pipeline file changes.

## Done when
- `steps::unused_imports` holds no logic of its own and does not read `Node`
- Every unused-imports fixture, every gjf fixture and the dev corpus pass
