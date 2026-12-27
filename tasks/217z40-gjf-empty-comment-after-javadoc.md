# Drop the Javadoc in front of `/**/` when unused imports are removed

Bounded context: `gjf` (`Used::documented` in `src/gjf/unused_imports.rs`). A formatting difference of accepted sources: jeer keeps an import the oracle removes.

javac reads `/**/` as an empty documentation comment. The last documentation comment in front of a declaration is the one it has, so `/**/` replaces a Javadoc in front of it, and the names in that Javadoc keep no import. jeer's lexer has `/**/` as a `BlockComment`, and `documented` passes over it. `/***/` and `/** */` are read as the oracle reads them.

## Measured

With the Spotless oracle at 9a15728bb, in the profiles gjf and unused-imports alike. Every source starts with `import a.B;`.

| source behind the import | oracle | jeer |
| --- | --- | --- |
| `/** {@link B} */ /**/ class A {}`, on one line or on three | removes | keeps |
| the same in front of a field, a method or an enum constant | removes | keeps |
| `/** {@link B} */`, `// c`, `/**/`, `class A {}` | removes | keeps |
| `/// {@link B}`, `/**/`, `class A {}` | removes | keeps |
| `/** {@link B} */ /**/ package p;` in front of the import | removes | keeps |
| `/** {@link B} */ /***/ class A {}`, `/** {@link B} */ /** */ class A {}` | removes | removes |
| `/** {@link B} */ /* */ class A {}` | keeps | keeps |
| `/**/ /** {@link B} */ class A {}` | keeps | keeps |
| `/** {@link B} */ @X /**/ class A {}`, `/** {@link B} */ public /**/ class A {}` | keeps | keeps |

A kept import can also make jeer refuse a source. The oracle accepts this one, as the only names of `List` and `Map` are in the dropped Javadoc:

```java
/** Uses {@link List}. */

/**/ import /*c*/ java.util.List;
import java.util.Map;
class A {}
```

## Done when
- Each row gives the oracle's output, pinned by a fixture in the gjf table, one in the unused-imports table and a small test of the names that are found
- Generated declarations with `/**/` among the comments in front of them agree with the oracle, and nothing that agrees today differs
- The dev corpus still matches every file, and every fixture passes
