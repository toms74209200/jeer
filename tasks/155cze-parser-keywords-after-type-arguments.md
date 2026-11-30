# Read new, class and super after a selector's type arguments as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

After a `.` and type arguments, javac's term3 identifier loop reads `class` and `new` with `if (typeArgs != null) return illegal();` and `super` through superSuffix(typeArgs, t); term3Rest reads `super` with `arguments(typeArgs, t)`, `new` with `if (typeArgs != null) return illegal();` and anything else with ident(true). jeer's selectors take `new` and `class` after a `.` only without type arguments, and read every other token after type arguments through name(), so each gives `<identifier> expected`. Found in the review of task 155czb, oracle against jeer, in a method body:
- `x = a.<T>new B();`: `illegal start of expression` against `1:31: <identifier> expected`
- `x = a.<T>class;`: `illegal start of expression` against `1:31: <identifier> expected`
- `x = a.<T>super.g();`: `'(' expected` against `1:31: <identifier> expected`
- `a.<T>super();`: the oracle formats it, against jeer's `1:27: <identifier> expected`
- `x = f().<T>new B();`: `illegal start of expression` against `1:33: <identifier> expected`
- `x = f().<T>super.g();`: `'(' expected` against `1:33: <identifier> expected`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each rejected case with javac's message at javac's line, and formats `a.<T>super();` as the oracle does
