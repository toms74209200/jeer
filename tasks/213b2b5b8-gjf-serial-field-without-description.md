# Reject a markdown comment whose @serialField has no description

Bounded context: `gjf` (`src/gjf/unused_imports.rs`, `src/gjf/unused_imports/`). Depends on task 213b2b5b4.

In the unused-imports profile, the oracle rejects this input with a `NullPointerException` in `removeUnusedImports` (`Cannot invoke "java.util.List.stream()" because "trees" is null`), while jeer formats it:

```java
import a.B;

/// Text.
///
/// @serialField x B
class A {}
```

`/// @serialField x }` in its place is rejected in the same way. Without the `/// Text.` line above the tag, the oracle formats the first input and keeps the import, so the rejection depends on more than the tag.

## Done when
- jeer rejects the two inputs above as the oracle does, by the condition under which the JDK reaches the null description, and still formats the input without `/// Text.`
- Oracle fixtures of our own in the unused-imports table cover the three inputs, and one whose `@serialField` has a description, and a small test checks each arm
