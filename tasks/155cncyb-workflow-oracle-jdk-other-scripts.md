# Check the oracle's JDK build in the other scripts that run GJF

Bounded context: `scripts/` and `docs/` (a workflow change, no `src/`).

Task 155cncya makes `scripts/oracle.sh` require the JDK build in `oracle/jdk-version`; other scripts that run google-java-format's jar or JDK APIs still check only that the JDK is version 25. Found in task 155cncya's review:
- `scripts/layout-oracle.sh` runs GJF's jar directly with only the version-25 check
- `scripts/generate-letter-table.sh`, `scripts/generate-identifier-table.sh` and `scripts/generate-entity-table.sh` make the same check, with "the oracle's" in their messages
- `docs/development.md` §8.4 still says "the build the oracle's JDK 25 reports" of the javac-parser row

## Done when
- Each script either goes through `oracle.sh`'s build check (or one shared with it) or says why version 25 is enough for it, its message no longer calling it the oracle's
- §8.4 names the build through `oracle/jdk-version`
