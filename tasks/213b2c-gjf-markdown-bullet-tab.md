# Format the `///` bullets followed by a tab

Bounded context: `gjf` (`src/gjf/javadoc/`). Depends on tasks 213b2b5b3 and 213b3c.

`markdown::parse` stops with `Stop::NotPorted` for a bullet followed by a tab, so `gjf::step` returns these files unchanged. GJF formats the ones javac does not throw on (`/// -\tab` as is, `///   -\ta` then `///   b` as `/// -\ta b`), and jeer's writer gives that output once the stop is gone. Where javac throws on GJF's output, tasks 213b2a, 213b2b1 to 213b2b5b3 and 213b3a to 213b3c have unused import removal reject it.

The gjf profile also accepts these sources, which the oracle refuses with `Range [4, 3) out of bounds for length 3 (...)` (measured at 004ad4056; `-\ta` is a dash, a tab and an `a`):

- `;`, `/// -\ta`, `@X int x;`
- `/** c */ ;`, `/// -\ta`, `int x;`
- `;`, `/// -\ta`, `class A {}`

## Done when
- `markdown::parse` has no `Stop::NotPorted` outcome for a bullet followed by a tab
- Oracle fixtures of our own in the gjf table cover a bullet followed by a tab that GJF formats and one whose output javac throws on, after a paragraph line, in a fenced code block, inside an inline tag and inside a block tag
- The three sources behind a leading semicolon are refused with the oracle's message
