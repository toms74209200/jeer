# Read the markdown reference links that commonmark reads

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2b5b9.

`references` (`src/gjf/unused_imports/references.rs`) finds the reference links of a `///` comment by its own scan. The JDK reads them with commonmark-java, whose inline and block parsing decides what is a link. In the unused-imports profile, with `import a.B;` and the comment above a class, these differ:
- The oracle keeps the import and jeer removes it:
  - `/// [B](x y)` and `/// [B](`: the text after the label is no valid link destination, so `[B]` stands as a reference
  - `/// \\[B]`: the first backslash escapes the second, not the bracket
  - `` /// `x [B] ``: an unmatched backtick opens no code span
  - ```` /// ``a ` b`` [B] ````: a code span closes only at a run of backticks of the same length
- The oracle removes the import and jeer keeps it:
  - `/// ![B]` and `/// ![x][B]`: an image, not a link
  - `/// [B]: http://x`, a blank `///` line, then `/// [B]`: the comment defines the link itself
  - `/// [B#f(C,` then `/// > D)]`: the block quote ends the paragraph, so the label never closes
  - `/// <a href="[B]">`: raw HTML
  - `/// <http://x[B]>`: an autolink
  - `/// Text.`, a blank `///` line, then `///     [B]`: an indented code block

If this is too large for one branch, the task is sliced.

## Done when
- The links of a `///` comment are found by the control flow of commonmark-java as the JDK holds it, and the inputs above give the oracle's output
- Oracle fixtures of our own in the unused-imports table cover each input above, and small tests check each arm
