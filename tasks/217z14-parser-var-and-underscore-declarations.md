# Refuse the `var` and `_` declarations that javac refuses

Bounded context: `parser`.

jeer formats declarations that the oracle rejects, because javac refuses the name of the type or of the variable:

- `class A { var @X [] c, d; }`: `'var' is not allowed in a compound declaration`
- `class A { final @P var[] @X [] c, d; }`: `'var' is not allowed as an element type of an array`
- `class A { yield @X [] c; }`: `'yield' is not allowed here`
- `catch (Q | @X var c)`: `'var' is not allowed here`
- `try (B _[] = c) {}`: `the underscore keyword '_' is not allowed to be followed by brackets`
- `class A { void f(int _) {} }`: `underscore not allowed here`

## javac's rules

All in `JavacParser` of JDK 25. "Restricted" is one of `var`, `yield`, `record`, `sealed`, `permits`.

1. `variableDeclaratorRest` declares the variables of fields, locals, a `for` and resources. It reads the dimensions and the initializer, then takes the innermost element type without its annotations. A restricted name other than `var` is `not allowed here`. For `var`, the first declarator is refused as `an element type of an array` when the outermost level of its type is a plain array. An annotated outermost level is no `TYPEARRAY`, so it passes. Each later declarator is refused as `a compound declaration`. The error stands at the name of the type.
2. `unannotatedType(false)` refuses a restricted name with plain dimensions or none. `parseType` reads the annotations before it, so they do not hide the name. `restrictedTypeName` does not look into an annotated array. A `catch` alternative, a cast, a bound of a cast and the type of a member all use it.
3. `identOrUnderscore` reads the name of a local variable, a `for` variable, a resource, a pattern, and the `_` of a `catch` or lambda parameter. It refuses a `_` whose next token is `[` before anything else about the declaration is checked. An annotated dimension after the `_` is accepted.
4. `variableDeclaratorId` reads the name of a method or constructor parameter and of a record component with `qualident`, which refuses every `_` at its place.

## jeer

- Rule 1: `field` of `src/parser/declarations.rs` calls `declarators` with `VariableType::Explicit`, whatever the type. Local variables pass `VariableType::from(&ty)` and follow the rule. A throwaway change that passed the type of the field too left 10 of 1134 differing rows of fields, all of which crash GJF, with no new one.
- Rule 2: `Type::named` of `src/parser/types.rs` gives no name when the type has annotations of its own. `Restriction` is therefore `Unrestricted` at the places that read the annotations as part of the type: `UNRESTRICTED_TYPE_OR_VOID` in `CatchClause`, casts (`src/parser/parens.rs`) and the type after the type parameters of a method.
- Rule 3: no grammar reports this message. The names are read by `Named` and `DeclaratorGrammar` (`src/parser/declarations.rs`), `CatchClause` (`src/parser/control.rs`), `ParameterName` (`src/parser/lambdas.rs`) and the grammars of patterns.
- Rule 4: `ParameterGrammar` (`src/parser/declarations.rs`) and `ComponentGrammar` (`src/parser/type_declarations.rs`) take a `_` as a name.

## Measured

At 4e8b5f72, whose parser is that of master 78bfcde5, over 13668 sources, each without a modifier, with `final`, `@P` or both. "array", "compound", "here", "brackets" and "underscore" stand for the messages above; the messages are the first ones. `T` is `int`, `int @X []` or `a.var @X []`.

| declaration | place | oracle | jeer |
| --- | --- | --- | --- |
| `var @X [] c, d`, `var @X [][] c, d`, `var @X [] @X [] c, d`, also with `d[]`, `d @X []` or `c @X []` | field of a class or an interface, static field of a record | compound | formats |
| `var[] @X [] c @X [], d` | the same | compound | formats |
| `var @X [] c[], d`, `var[] @X [] c, d`, `var[] @X [] c[], d` | the same | array | formats |
| `var @X [] c[]`, `var[] @X [] c` | the same | array | `expected token` of GJF |
| `yield @X []`, `record @X []`, `sealed[] @X []` or `permits @X []` with any declarators | the same, or a field without a class | here | formats |
| `final sealed[] @X [] c` | the same | here | `illegal start of type` |
| all rows above | local variable, `for`, enhanced `for`, resource where the form exists | rejects | the same message |
| `var c`, `var[] c`, `var c, d`, `yield c` | field | rejects | the same message |
| `Q \| @X var c`, `Q \| @X var[] c`, `Q \| @X yield c`, `Q \| @X var \| R c` | `catch` | here | formats |
| `Q \| var c`, `@X var c`, `@X var \| Q c` | `catch` | here | the same message |
| `(@X var) x`, `(@X var[]) x`, `(@X yield) x`, `(B & @X var) x` | cast | here | formats |
| `<T> @X var c() {}`, `<T> @X var[] c() {}` | method | here | formats |
| `@X var` | `extends`, bound, type argument, creation, `instanceof`, method parameter, record component | rejects | the same message |
| `T _[]` | local variable with an initializer, first part of a `for`, enhanced `for`, resource, `catch`, lambda parameter | brackets | formats |
| `T a, _[] = x` | local variable | brackets | formats |
| `var _[]`, `var[] _[]` | the same places as `T _[]`, except `catch` | brackets | array |
| `T _[]`, `var @X [] _[]` | local variable without an initializer | brackets | `= expected` |
| `T _[]`, `var @X [] _[]` | `instanceof`, `case`, component of a record pattern | brackets | `';' expected`, `: or -> expected`, `')' expected` |
| `T _[]` | lambda parameter after `var b` | brackets | `invalid lambda parameter declaration` |
| `T _`, `T _ @X []` | places of `T _[]` with an initializer | formats or rejects | the same, except for the rejections of GJF itself below |
| `T _`, `T _[]`, `T _ @X []`, `T... _` | method or constructor parameter | underscore | formats |
| `T _` | record component | underscore | formats |
| `T _[]`, `T _ @X []` | record component | underscore | `',', ')', or '[' expected` |
| `T _`, `T _[]` | field | underscore | the same message |

Not part of this task, since javac accepts them: GJF itself rejects `var c @X [] = x` as a local variable, in a `for` or as a resource, `int c @X [] = x` as a resource, and any dimensions after the name of a union `catch`, while jeer formats them. The dimensions of a record component belong to `217z11-parser-varargs-parameter-forms.md`.

Slice the task by rule if one branch gets too large; the four rules do not depend on each other.

## Done when
- Each row that differs gives the oracle's rejection at its line and column, and each row that agrees still does
- Oracle fixtures of our own in the gjf table cover each message at one place of each rule, and white-box tests of the parser cover each arm
- The dev corpus still matches every file, and every fixture passes
