# Read annotations after a method's type parameters as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's classOrInterfaceBodyDeclaration reads annotations after a member's type parameters (annosAfterParams) and adds them to its modifiers, so a method may carry them before its return type. jeer reads them as part of the type, and before `void` rejects them. Found in task 155cnh, oracle against jeer, in a class body:
- `<T>\n @Q void m() {}`: the oracle formats it as `<T> @Q void m() {}` against jeer's `3:6: illegal start of type`

## Done when
- Oracle fixtures, added in a fixtures task first, cover the case above across a newline and a comment, and pass
- The parser reads annotations after a method's type parameters as javac does
