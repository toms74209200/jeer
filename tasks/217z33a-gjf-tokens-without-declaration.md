# Refuse tokens that no declaration of the unit holds

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/cleanups/requested.rs`). Prerequisite: none.

javac (JDK 25) accepts a file of modifiers that starts with an annotation and holds nothing else, and leaves them out of its tree: the unit has no package, no import and no declaration, but the file has tokens. google-java-format refuses such a file. jeer's parser still refuses it itself, which task 217z33b ends. When only the parser is changed, jeer accepts `@A` and prints it back, so the formatter has to be ready first.

What GJF does with a unit that has no declaration, in this order:

1. `CleanupScanner.checkTopLevelSemicolons` drops every `;` outside the spans of the package, the module, the imports and the declarations. Without any span that is every `;` of the file, those in a class body or a lambda inside an annotation too. GJF then parses what is left, and that is where its "';' expected" at a field or a local variable comes from. jeer drops only the top level semicolons that are items of the unit.
2. `Formatter.format` calls `builder.sync` with the length of the text behind the last declaration, which refuses the first token that was not written. jeer's `format_cleaned` does not, and `Builder::build` writes the tokens that are left as they are.
3. The place of that error is the end of the text, taken from javac's line map. No line starts there, so a line break at the end of the file counts as the last column of its line. `Located::at` starts a new line.

| source | after the cleanups | oracle |
| --- | --- | --- |
| `@A` | the same | 1:3 did not generate token "@" |
| `@A\n` | the same | 1:4 did not generate token "@" |
| `@A\n\n` | the same | 2:2 did not generate token "@" |
| `// c\n@A` | the same | 2:3 did not generate token "@" |
| `@X(new B() { ; })` | `@X(new B() {})` | 1:15 did not generate token "@" |
| `@X(new B() { int x; })` | `@X(new B() { int x})` | 1:19 ';' expected |
| `@X(new B() { void f() { int x; } })` | `@X(new B() { void f() { int x} })` | 1:30 ';' expected |
| `@X(() -> { return; })` | `@X(() -> { return})` | 1:18 illegal start of expression |

A `\n` stands for a line break.

`unit_start` returns nothing for exactly these units, so the first rule needs no list of the forms. The errors the parser reports keep the place `Located::at` gives them: `package a; @A` with a line break behind it is refused at 2:1 by the oracle as well.

No source reaches the refusal before task 217z33b. Small tests can: `ast_cleanups` takes the unit and the tokens apart, and `format_cleaned` takes a `Parsed`, so the unit of an empty text together with the tokens of a row is what the parser will return.

## Measured

With a prototype of the three rules alone, no result changes: 150,097 prefixes of the fixture inputs, 15,000 generated files of annotations and the dev corpus with the profile gjf, and at least 47,726 of these sources with each of the other nine profiles. With the parser's rule on top, every row agrees with the oracle.

## Done when
- Small tests pin the text after the cleanups for every row, and the place and the message for the rows that are not refused by the second parse
- No result of the ten profiles changes on the fixtures, their prefixes and the dev corpus, with and without `--check`
- Accepted sources are not formatted more slowly
- The dev corpus still matches every file, and every fixture passes
