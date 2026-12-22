# Run the configured steps on the files given

Bounded context: `files` (`src/files.rs`, `src/files/`). Depends on tasks 216b1 and 216c1.

`jeer --config <file> <path>...` and `jeer --config <file> --changed[=<revision>]` run the steps listed in a configuration file of jeer's own. The build script is not read: it is a program, so its steps can come from variables, conditions or plugins that jeer cannot evaluate. The file holds the step calls of the Spotless `java` block as they are written there, one per line, so switching over is copying those lines:

```
// copied from build.gradle.kts
toggleOffOn()
importOrder()
removeUnusedImports()
googleJavaFormat("2.0.0").reflowLongStrings()
trimTrailingWhitespace()
endWithNewline()
```

## The format
- A line is blank, a `//` comment, or exactly one of these calls, with white space around it ignored: `toggleOffOn()`, `importOrder()`, `removeUnusedImports()`, `googleJavaFormat("2.0.0")`, `googleJavaFormat("2.0.0").reflowLongStrings()`, `trimTrailingWhitespace()`, `endWithNewline()`. The version may also stand in single quotes, as in a Groovy build script
- The steps run in the order of their lines. `toggleOffOn()` fences every step wherever it stands, and repeating it changes nothing, as in Spotless
- Any other line is an error with its line number that names what jeer does not reproduce: an unknown step (`licenseHeader(...)`), an argument (`importOrder("java")`), an option (`.aosp()`), a setting (`lineEndings = ...`) or text after the call
- `googleJavaFormat()` without a version is an error, since the version it means depends on the Spotless release, as is any version other than the one jeer reproduces; both errors name that version
- A step listed twice is an error, as in Spotless, whatever its options
- A file without a step to run, and a file that is not UTF-8, are errors

## The command line
- The path is always given: jeer searches no directory for a configuration, so the working directory never changes which steps run
- `--config` and `--profile` together, and neither of them, are argument errors, and the usage line of the paths and the one of `--changed` show both options. `--stdin` takes `--profile` only, and its usage line stays as it is
- `files` plans the configuration's path as its own data and reads it once in its side-effect module. An invalid configuration ends with the exit code of a usage error and an unreadable one with that of an internal error, and in both cases no source file is read or written

No crate is needed: the format is a fixed set of lines, parsed with std at the boundary of `files` into the `Spotless` value of task 216c1.

## Done when
- Medium tests run jeer with a configuration on a temporary project and get the oracle's output, taken from committed fixtures whose profile has the same Spotless setup, with one configuration of several steps and one with the fence; others cover an unreadable and an invalid configuration that leave the files untouched
- Small tests cover parsing each call, the order, every error above, choosing between `--config` and `--profile`, and the error when neither is given
- A step or option of Spotless that jeer does not reproduce is rejected with an error naming it, never ignored
