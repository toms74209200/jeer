# Describe jeer in the README

Bounded context: `README.md` (no `src` change). Depends on tasks 180a, 180b, 191, 216b2, 216c2, 216d and 216e.

README.md holds only the project's name and one line.

## Done when
- README.md describes installation, the CLI (`--stdin`, files and directories, `--check`, `--check --format=json`, `--diff`, the changed-files mode, `--profile`, the exit codes) and the configuration of task 216c2, with its fixed `lineEndings = LineEnding.UNIX`, and that a file with a failing step is not written, unlike in Spotless, each checked against the binary
