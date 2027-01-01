# Read the names before the name of a variable in the walk

Bounded context: `gjf`. Prerequisite: none.

RemoveUnusedImports visits the name expression of a variable, so it keeps an import of the first name of a qualified one. `src/gjf/walk.rs` does this for `Parameter::Receiver` alone. The field `dimensions` of `Catch`, `Component` and the explicit lambda parameter is a `DimensionsOrQualifier`: either the dimensions behind the name, or as `Qualifier` the names before it, which are at least one. The walk has to read the first of them. It sees no dimensions there today. The parser accepts no such name until 217z65e, so a small test parses a source with a plain name and puts the names before it into the tree. Commit 3796b8857 holds such a test in `src/gjf.rs`. The visitor needs no change: it writes the last name alone, as google-java-format does.

| source | oracle, unused-imports | jeer |
| --- | --- | --- |
| `import x.b; class A { void f() { try { } catch (E b.c) { } } }` | keeps the import | 1:54 ')' expected |
| `import x.b; record A(int a, B b.c) { }` | keeps the import | 1:34 ',', ')', or '[' expected |
| `import x.b; class A { Object o = (int a, B b.c) -> 1; }` | keeps the import | 1:47 ',', ')', or '[' expected |

## Done when
- The walk reads the first name of each of the three, pinned by small tests
- No answer of jeer changes in either profile
- The dev corpus still matches every file, and every fixture passes
