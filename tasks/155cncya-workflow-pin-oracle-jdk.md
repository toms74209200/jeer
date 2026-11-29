# Pin the oracle's JDK build

Bounded context: `.devcontainer/`, `.github/workflows/` and `scripts/` (a workflow change, no `src/`; the workflow file needs a human push).

docs/development.md §8.4 says javac's pinned parser source, jdk25u's `jdk-25.0.5.1+2`, is the build the oracle's JDK reports, which holds today (`java -version`: 25.0.5.1+2, a Microsoft build), but nothing keeps the oracle on that build. Found in task 155cncy's review:
- `.devcontainer/devcontainer.json`: the java feature names no version
- `.github/workflows/job-fixtures-oracle.yml`: CI runs the oracle on temurin with `java-version: '25'`, another vendor and a floating build
- `docs/development.md` §8.4 states a match that nothing checks

## Done when
- The devcontainer and CI run the oracle on the JDK build the `javac-parser` row names, or a check compares `java -version` with that row's tag wherever the oracle runs and fails on a mismatch
