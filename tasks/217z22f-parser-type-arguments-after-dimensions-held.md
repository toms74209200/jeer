# Hold type arguments behind the dimensions of a name in the tree

Bounded context: `parser`. A refactoring: no answer changes. Prerequisites: 217z22d, 217z22e. 217z22g and 217z22h follow.

javac's rule (`JavacParser` of JDK 25): `typeArgumentsOpt` in `term3` takes type arguments behind the dimensions of a name, and `term3Rest` goes on behind them: `a[]<T>.b[]` is a type. Behind a primitive type with dimensions there are none.

Only the target of `instanceof` has them (`arguments` of `TestedType::Type`). A parameter, a component, a pattern and a parameter of a lambda hold a `TypeOrVoid` with its `TypeRest`, the other places an `ArgumentType` of both. So `TypeRest` is the one place that reaches them all. `src/gjf` takes the two apart only in `DeclaredType::selected` and in the walk of `TypeRest`, and it does not match `TypeRest` in full, so a new field of it compiles there.

Do not accept such a type before `src/gjf` reads the arguments: the formatter would refuse the file, and `unused-imports` would remove an import that only the arguments use. Look for a better order first; `arguments` of `TestedType` and a field of `TypeRest` are two places for one fact, and `src/gjf` matches the first by its name.

## Done when
- The parser reads the arguments into the tree and refuses the type where it does today, with the same message, line and column
- The order of annotations (`TypeRest::annotated`) counts those of the arguments
- `src/gjf` compiles unchanged, and no source changes its answer in any profile
- The trees are no larger (`ArgumentType` has no room to grow, see 217z3b under "Shared with"), no nesting shape takes more stack, and ordinary sources are parsed no more slowly
- The dev corpus still matches every file, and every fixture passes
