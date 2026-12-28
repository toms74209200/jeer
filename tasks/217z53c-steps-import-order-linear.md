# Read the lines of the import order step in linear time

Bounded context: `steps` (`src/steps/import_order.rs`). Prerequisite: none.

The import order step looks each new import up in the list of all earlier ones, and for each line it looks for a character that is no white space from the start of the line on. So the time grows with the square of the number of imports, and with the square of the length of a run of blank lines.

Measured in instructions of the whole program with the profile import-order:

| source | 1,000 | 2,000 | 4,000 |
| --- | --- | --- | --- |
| sorted imports, then `class C { }` | 20.2M | 76.1M | 295.5M |
| one import, blank lines, then `class C { }` | 6.9M | 26.5M | 104.8M |
| two imports, then a class with lines of code | 0.9M | 1.7M | 3.1M |

## Done when
- The instructions of the first two rows at most triple when the number of lines doubles
- A file of the dev corpus with an ordinary import list takes no more instructions than before
- No generated source and no fixture that agrees with the oracle today differs
- The dev corpus still matches every file, and every fixture passes
