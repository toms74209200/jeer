# Leave the markdown links that the comment defines itself

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on tasks 213b2b5c1d and 213b2b5c1e.

commonmark-java takes the link reference definitions off the start of each paragraph (`LinkReferenceDefinitionParser`), and the JDK turns a label into a program reference only when no definition in the same text has it. The table and setext heading starts read the paragraph without its definitions. In the unused-imports profile, with `import a.B;` and the comment above a class, the oracle removes the import and jeer keeps it for:
- `/// [B]: http://x`, alone, or with a blank `///` line and `/// [B]` before or after it
- the same definition written `/// [b]: http://x`, `/// [ B ]: http://x`, `/// [B]: x "[B]"`, `/// [B]: x` then `/// "a [B]"`, `/// [B]:` then `/// x`, `/// > [B]: x`, `/// - [B]: x`, or after `/// [C]: x`
- `/// [1]: [B]`: the label is the destination
- `/// [B#f(C)]: x`, a blank `///` line, then `/// [B#f(C)]`

Both keep it for `/// [B]: x y`, for `/// a` then `/// [B]: x`, for `/// [C]: x` then `/// [B]`, for `/// [`, a label of 1000 characters, then `]: [B]`, for `/// @see C [B]: x` (the reference precedes the label), and for `/// [B#f(C\[\])]: x`, a blank `///` line, then `/// [B#f(C\[\])]`: the JDK looks the label up with its `\[\]` replaced by `[]`, while the definition keeps the escapes.

## Done when
- The definitions are read by the states of `LinkReferenceDefinitionParser`, and a link names a program element only when its label, normalized as commonmark-java does it, has no definition in the same text
- Oracle fixtures of our own in the unused-imports table cover the inputs above, and small tests check each arm
