# Reflow a markdown comment in a file without a declaration

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

For a file that holds only `/// x` and `/// y` on two lines, the oracle writes the one line `/// x y`, while jeer keeps two lines. Without the space after the slashes (`///x`, `///y`) the oracle writes the same line and jeer `/// x`, `/// y`. White space or form feeds around the comment make no difference.

With `class A {}` after the comment both join the lines, and with `class A {}` before it both keep them. So GJF decides by where the comment stands, and jeer misses the file whose only content is the comment. What GJF looks at is taken from its source, together with the files that hold only a package declaration or imports besides the comment.

## Done when
- A `///` comment in a file without a type declaration is reflowed exactly where GJF reflows it
- Oracle fixtures of our own in the gjf table cover the comment alone, in both spellings, after a package declaration and after an import, and small tests check each arm
