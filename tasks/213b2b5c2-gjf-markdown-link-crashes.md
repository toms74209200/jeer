# Reject the markdown links on which the JDK crashes

Bounded context: `gjf` (`src/gjf/unused_imports.rs`, `src/gjf/unused_imports/`). Depends on tasks 213b2b5b8 and 213b2b5c1.

In the unused-imports profile, the oracle rejects these comments above a class with an exception in `removeUnusedImports`, while jeer formats them:
- `/// [][B]`: `NullPointerException`
- `/// [B` then `/// ]`, and `/// [` then `/// B]`: `NoSuchElementException`

## Done when
- jeer rejects the three inputs above as the oracle does, by the condition under which the JDK reaches each exception
- Oracle fixtures of our own in the unused-imports table cover them, each next to a close input that is formatted, and small tests check each arm
