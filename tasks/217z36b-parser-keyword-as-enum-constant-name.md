# Refuse a keyword as the name of an enum constant as javac does

Bounded context: `parser`. Prerequisite: none.

`JavacParser.enumeratorDeclaration` (JDK 25) reads the name of an enum constant by `ident`, behind the annotations and the type arguments. `this`, `assert` or `enum` there is an error of its own at the word, and `this` is a name while the first formal parameter of a method or a constructor is read. `EnumConstantGrammar` in `src/parser/type_declarations.rs` has a list of its own instead, which knows the identifier and the underscore only: it reports a missing name before the word, and refuses the constant named `this` that javac accepts. Fields and methods read their name by the grammar `Name` since 217z36; the enum constant is what is left of that task.

Measured at the head of 217z36, the same in the profiles gjf and unused-imports:

| source | oracle | jeer |
| --- | --- | --- |
| `enum E { @A this }` | 1:13 as of release 8, 'this' is allowed as the parameter name for the receiver type only (...) | 1:12 <identifier> expected |
| `enum E { @A assert }` | 1:13 as of release 1.4, 'assert' is a keyword, and may not be used as an identifier | 1:12 <identifier> expected |
| `enum E { @A enum }` | 1:13 as of release 5, 'enum' is a keyword, and may not be used as an identifier | 1:12 <identifier> expected |
| `enum E { X, @A this }` | 1:16 as of release 8, 'this' is allowed as the parameter name for the receiver type only (...) | 1:15 <identifier> expected |
| `enum E { E, @A assert(1) { } }` | 1:16 as of release 1.4, 'assert' is a keyword, and may not be used as an identifier | 1:15 <identifier> expected |
| `enum E { @A enum` | 1:13 as of release 5, 'enum' is a keyword, and may not be used as an identifier | 1:12 <identifier> expected |
| `enum E { @A this #` | 1:13 as of release 8, 'this' is allowed as the parameter name for the receiver type only (...) | 1:12 <identifier> expected |
| `enum E { @A \u0061ssert }` | 1:13 as of release 1.4, 'assert' is a keyword, and may not be used as an identifier | 1:12 <identifier> expected |
| `class A { Object o = new B() { enum E { @A enum } }; }` | 1:44 as of release 5, 'enum' is a keyword, and may not be used as an identifier | 1:43 <identifier> expected |
| `class A { void f(@B(new C() { enum E { @D this } }) int a) { } }` | accepted | 1:42 <identifier> expected |
| `class A { void f(@B(new C() { enum E { @D this(1) { int this; }, F } }) int a) { } }` | accepted | 1:42 <identifier> expected |
| `class A { A(@B(new C() { enum E { F, @D this; void this() { } } }) A this) { } }` | accepted | 1:40 <identifier> expected |
| `class A { void f(int a, @B(new C() { enum E { @D this } }) int b) { } }` | 1:50 as of release 8, 'this' is allowed as the parameter name for the receiver type only (...) | 1:49 <identifier> expected |
| `enum E { @A _ }` | 1:13 underscore not allowed here | the same |
| `enum E { @A int }` | 1:12 <identifier> expected | the same |
| `enum E { @A }` | 1:12 <identifier> expected | the same |
| `enum E { this }` | 1:10 enum constant expected here | the same |
| `enum E { X, enum }` | 1:13 enum constant expected here | the same |
| `enum E { @A var, yield, record, sealed, permits, when }` | accepted | the same |

A constant without annotations in front of such a word does not reach this place: javac takes the word for the start of a member there, as jeer does.

Of 3,000 sources generated for members and enum constants inside an annotation of a formal parameter 205 differ this way, 14 of them refused wrongly; in unused-imports 96 of 1,500, 6 of them refused wrongly. Of 24,000 generated for members of every kind in every kind of type one differs.

Reading the name by `Name` in place of the list settles every row, with no other answer changed on those sources or on any prefix of a fixture input. It was left out of 217z36 for its cost alone: `Ident::run` is always inlined and its refusal is a call that returns through memory, so the result of the name stays in the frame. The frame of `EnumConstantGrammar::run` grew from 920 to 1,064 bytes (the greatest depth of `enum E { X { ` nested fell from 73,016 to 72,704, of an enum constant with an anonymous class as its argument from 33,816 to 33,752), and each constant took 58 instructions more (0.43% on a corpus file of 2,600 constants, under 0.02% elsewhere). Reading the name first with the refusal of `<` on its failure, a direct read of an identifier in front of `Name`, `Alt(Refuse(..), Name)` and the input passed by value to the refusal each kept part or all of that cost. The form to find keeps the result of the name out of the frame.

## Done when
- Every row is reported as the oracle does, pinned by small tests, and the accepted ones by an oracle fixture in gjf and in unused-imports
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack: the bodies and the arguments of nested enum constants among them
- The dev corpus still matches every file, and every fixture passes
