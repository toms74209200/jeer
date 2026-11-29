# Report assert and enum as a name as javac's ident() does at every site

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's ident() reports `assert` as `as of release 1.4, 'assert' is a keyword, and may not be used as an identifier` and `enum` as `as of release 5, 'enum' is a keyword, and may not be used as an identifier`, at the keyword, wherever it reads a name. Task 155cm makes `Parser::name`, jeer's ident(), report both, so its other callers now give javac's message, with no fixture to guard them. The type sites below do not read their names through `name()`. Found in task 155cm's review, oracle against jeer:

`name()`'s other callers, which match the oracle and need fixtures (master gave `<identifier> expected`):
- `package a.` then `assert;`, `import a.` then `assert;`, `import` then `enum.b;`, `import static a.` then `enum;`
- `module a.` then `enum {}`, `requires b.` then `assert;`, `exports b to` then `enum;`
- in a method body: `x = a.` then `assert;`, `x = a.b().` then `enum;`, `a.` then `enum();`, `this.` then `enum = 1;`, `a.<b>` then `enum();`, `x = a::` then `assert;`, `x = a::<b>` then `enum;`, `a.b.` then `assert x;`
- on a method: `@` then `enum`, and `@a.` then `assert`

Type sites, against another message from jeer:
- `class A extends` then `enum {}`: `L2 ... 'enum' is a keyword` against `2:5: illegal start of type`; `implements` then `assert {}`: `L2 ... 'assert' is a keyword` against `2:5: illegal start of type`
- `void f() throws` then `enum {}`: `L3 ... 'enum' is a keyword` against `2:18: <identifier> expected`
- a field `a.` then `enum x;`: `L3` against `2:4: <identifier> expected` (class_type_name's loop goes on after a dot only for an identifier or `_`); a parameter `void f(a.` then `enum x) {}`: `L3` against `2:11: <identifier> expected`; `catch (a.` then `enum e) {}`: `L5` against `4:15: <identifier> expected`
- in a method body: `x = new` then `enum();`: `L4` against `3:12: <identifier> expected`; `x = new a.` then `assert();`: `L4` against `3:14: Punct(LParen) expected`; `x = (a.` then `assert) b;`: `L4` against `3:11: Punct(RParen) expected`
- a field `a<` then `enum> x;`: `L3` against `3:7: illegal start of type`; `a<b.` then `enum> x;`: `L3` against `2:6: > or ',' expected`; `a<? extends` then `enum> x;`: `L3` against `3:7: illegal start of type`
- `x = a instanceof` then `enum;` in a method body: `L4 ... modifier enum not allowed here` against `4:9: illegal start of type`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line
