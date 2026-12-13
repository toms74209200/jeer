# Remove the old forms that gjf no longer reads

Bounded context: `parser` (`src/parser/`). After task 168c4f.

Tasks 168c4c to 168c4e add typed forms beside the old ones (a package's `Modifiers`, `non-sealed` as three keyword modifiers, the token kind with trivia for the typed tree, and `Printing`'s fallible conversion if every annotation prints), and task 168c4f moves gjf to the new ones.

## Done when
- The parser no longer builds the old forms that no context outside it reads, and no gjf file changes; a form whose removal breaks a gjf site becomes a gjf task sorted before this one
- Every fixture and the dev corpus pass
