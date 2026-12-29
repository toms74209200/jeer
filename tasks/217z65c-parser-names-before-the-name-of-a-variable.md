# Carry the names before the name of a variable in the tree

Bounded context: `parser`. Prerequisite: none.

javac reads a qualified name for a catch parameter, a record component and an explicit lambda parameter. `Catch`, `Component` and `Explicit` hold the last name alone, and the parser refuses the source. google-java-format refuses it too, since it writes the last name alone. RemoveUnusedImports accepts it, and keeps an import that only the first name uses. A throwaway build that dropped the names before the last gave the oracle's message for these forms in the profile gjf, but removed the import from 25 of 2,500 generated sources in the profile unused-imports.

So the names have to be in the tree before the parser accepts them. This step puts them there: each of the three holds the names before its name, and the refusal of today reads them. 217z65d reads them in `src/gjf`, and 217z65e removes the refusal.

| source | oracle, unused-imports | jeer |
| --- | --- | --- |
| `import x.b; class A { void f() { try { } catch (E b.c) { } } }` | keeps the import | 1:54 ')' expected |
| `import x.b; record A(int a, B b.c) { }` | keeps the import | 1:34 ',', ')', or '[' expected |
| `import x.b; class A { Object o = (int a, B b.c) -> 1; }` | keeps the import | 1:47 ',', ')', or '[' expected |

## Done when
- The tree of each of the three holds the names before its name, and the parser reads them for its refusal
- No answer of jeer changes in either profile
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
