# Read an annotated primary as javac's term3 does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's term3 reads an `@` in an expression as MONKEYS_AT (JavacParser 1515-1552): it reads the type annotations, then a whole term3, and keeps the result only when it is a method reference, whose qualifier takes the annotations; a `.class` select is `no annotations are allowed in the type of a class literal`, another select is `illegal()`, and anything else is `illegal start of expression` at the first annotation. jeer reads the annotations and a type through `expression_type`, whose arguments `expression_argument` reads with no `void`; task 155cned ports isUnboundMemberRef for a name and term3's VOID case after annotations, and leaves the rest here. Found in task 155cned's review, oracle against jeer, in a method body:
- the oracle formats, jeer rejects: `x = @A "s"::length;`, `@A this::m`, `@A super::m`, `@A new B()::m` and `@A 'c'::m`
- the oracle reports the annotation's line, jeer a later one: `x = @A` then `1;`, `-1;` and `"s".length();` (`L3 ... illegal start of expression`); on one line, `x = @A 1;` and `x = @A -1;` differ in the message too
- term3's other starts: `x = @A <T>m();`, `x = @A @B [];` and `x = @A (a);`: `illegal start of expression` against `illegal start of type`
- a name after `@` takes isUnboundMemberRef's scan in term3: `x = @A B < c;` (`illegal start of expression` against `> or ',' expected`), `x = @A B<C>.class;` (`<identifier> expected` against jeer formatting it) and `r = @A B<void>::m;` (`illegal start of expression` against `illegal start of type`)
- an annotation after a comparison: `b = a < @c;`: `L3 ... illegal start of expression` against `illegal start of type`
- `g(a<b> @A []::new);`, handed over from task 155cnf, which isUnboundMemberRef settles as an expression (its `>` at depth 0 is followed by `@`): `illegal start of expression` against `illegal start of type`, term3 failing at the `[`
- the oracle rejects, jeer formats: `@A B;`, `@A a.b;`, `@A a.<T>m();` and `@A a[0];`; and `@A B.class`, `@A int.class` and `@A void.class`: `no annotations are allowed in the type of a class literal`

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- primary reads `@` as MONKEYS_AT does, and `Parser::expression_argument` (`src/parser/types.rs`, called from `expression_type` in `src/parser/expressions.rs`) is deleted, every type site reading with `type_or_void` (handed over from task 155cned, which needs it to keep `@A B<void>::m` rejected until then)
