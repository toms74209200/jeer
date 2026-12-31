# Report `non-sealed` in front of an initializer as javac does

Bounded context: `parser`. Prerequisite: none.

In a class body `non-sealed static { }` is refused by javac behind `non-sealed`, where an identifier is expected; jeer reads the modifiers and refuses the brace. This has nothing to do with the trial parse.

Measured at the head of 217z37a, profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { non-sealed static { } }` | 1:21 <identifier> expected | 1:29 illegal start of type |
| `class non { non-sealed static { } }` | 1:23 <identifier> expected | 1:31 illegal start of type |
| `class A { non-sealed { } }` | 1:14 <identifier> expected | the same |

Both sides refuse every row. Rare.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
