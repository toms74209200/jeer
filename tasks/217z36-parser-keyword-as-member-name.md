# Refuse a keyword or a restricted name of a member as javac does

Bounded context: `parser`. Prerequisite: 217z26a.

`JavacParser.ident` (JDK 25) has an error of its own for `this`, `assert` and `enum`, and gives it wherever a name is due. jeer reports a missing name instead when a member is declared. A member whose type is missing is read as a constructor by jeer when `(` follows its name; javac reads the name as a type first, and refuses `record`, `sealed`, `yield`, `var` or `permits` there. jeer accepts all five.

| source | oracle | jeer |
| --- | --- | --- |
| `class A { int this; }` | 1:15 as of release 8, 'this' is allowed as the parameter name for the receiver type only (...) | 1:14 <identifier> expected |
| `class A { int assert; }` | 1:15 as of release 1.4, 'assert' is a keyword, and may not be used as an identifier | 1:14 <identifier> expected |
| `class A { int enum; }` | 1:15 as of release 5, 'enum' is a keyword, and may not be used as an identifier | 1:14 <identifier> expected |
| `class A { record (int a) { } }` | 1:11 'record' is not allowed here | accepted |
| `class A { sealed () { } }` | 1:11 'sealed' is not allowed here | accepted |
| `class A { var (int a) { } }` | 1:11 'var' is not allowed here | accepted |
| `class A { permits (int a) { } }` | 1:11 'permits' is not allowed here | accepted |
| `class A { yield (int a) { } }` | 1:11 'yield' is not allowed here | accepted |
| `class A { record ( #` | 1:11 'record' is not allowed here | 1:20 illegal character: '#' |
| `class A { yield ( #` | 1:11 'yield' is not allowed here | 1:19 illegal character: '#' |

Measured at the head of 217z26a: of 160,000 sources generated for the places where the parser looks ahead, 157 differ by one of the three keywords, and 88 by a restricted name in front of `(`.

## Done when
- Every row is reported as the oracle does, pinned by small tests, with a row for each restricted name, and the accepted ones by an oracle fixture
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
