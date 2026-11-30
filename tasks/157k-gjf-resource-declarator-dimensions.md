# Format a try resource's declarator dimensions as google-java-format does

Bounded context: `gjf` (`src/gjf/`).

javac reads a try resource through variableDeclaratorRest, so its name may carry dimensions (`try (A x[] = null) {}`), and google-java-format formats them as a declaration's. Task 155cnja makes jeer's parser read them, as Dimension nodes after the resource's name, but jeer's visitor does not expect them there and returns the input unchanged. Found in task 155cnja, oracle against jeer, in a method body:
- `try (A` then `x[] = null) {}` on the next line: the oracle joins it to `try (A x[] = null) {}` against jeer leaving it split

## Done when
- Oracle fixtures, added in a fixtures task first, cover the case above across a newline and a comment, and pass
- jeer's visitor formats a resource's declarator dimensions as google-java-format does
