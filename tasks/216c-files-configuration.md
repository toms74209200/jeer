# Run the configured steps on the files given

Bounded context: `files` (`src/files.rs`, `src/files/`). Depends on tasks 216a and 216b1.

The open configuration question is decided here: interpret the Spotless block of `build.gradle(.kts)` or `pom.xml`, or read a configuration file of jeer's own with a migration path. The PR reports the decision and its trade-offs. `files`, which owns reading files since task 216b1, plans the configuration's path as its own data, reads it in its side-effect module, parses it at its boundary into the step list of task 216a and runs it on the files given; `--profile` stays for the fixtures and for stdin.

## Done when
- A medium test runs jeer on a temporary project with a configuration and gets the oracle's output for the same Spotless setup
- Small tests cover parsing the configuration and every error in it, choosing between a configuration and `--profile`, and the error when neither is given
- A step option of Spotless that jeer does not reproduce is rejected with an error naming it, never ignored
