# Accept a switch expression where javac reads a type

Bounded context: `parser`. Prerequisites: 217z3b and 217z3c. If the rows are too many for one branch, cut by the grammar that reads the type (`TYPE_OR_VOID`, the pushed selection of a parameter, `TypeTestTarget`, type arguments) and leave each group refused until its branch.

javac's rule (`JavacParser` of JDK 25): `case SWITCH` of `term3` returns its switch expression in any mode, without `term3Rest`. The caller goes on as behind any type, so the next token decides: a name makes a variable, a parameter or a binding, `(` behind the target of `instanceof` a record pattern, `>` or `,` ends a type argument. Nothing of a type may stand behind the switch: dimensions, a dot, type arguments and `::` are the caller's next token and refused there.

Three things refuse such a type:

- `insertAnnotationsToMostInner` throws an `AssertionError` for a tree that is no type ("Unexpected type tree: " with the first line of the switch expression), also when the source has an error elsewhere. It is called for type annotations (`B<@A switch (a) { }>`, `a instanceof @A switch (a) { }` without a binding) and for the ellipsis of a parameter. Annotations that are modifiers of the declaration do not reach it
- a `throws` clause, a creator, `permits`, `import` and `package` read a qualified name, not a type
- in a class body and in a statement `switch` starts a statement before any type is read; behind modifiers or type parameters it is a type. At the top level of a file it is a type as well

`for (switch (a) { } x : b)` and `try (switch (a) { } x = b)` are read with `term(EXPR | TYPE)` and belong to 217z78.

Measured at 202b03ff0 with the profile gjf, after the first slice of this task (errors inside the switch expression are javac's already). "crash" is the `AssertionError`, which the oracle reports without a place.

local variables:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { final switch (a) { } x = 1; } }` | formats | 1:28: illegal start of type |
| `class A { void f() { final switch (a) { } x; } }` | formats | 1:28: illegal start of type |
| `class A { void f() { final switch (a) { } x, y; } }` | formats | 1:28: illegal start of type |
| `class A { void f() { final switch (a) { } x[]; } }` | formats | 1:28: illegal start of type |
| `class A { void f() { final switch (a) { }[] x; } }` | 1:42: <identifier> expected | 1:28: illegal start of type |
| `class A { void f() { final switch (a) { }.b x; } }` | 1:42: <identifier> expected | 1:28: illegal start of type |
| `class A { void f() { final switch (a) { }<T> x; } }` | 1:42: <identifier> expected | 1:28: illegal start of type |
| `class A { void f() { final switch (a) { }::b x; } }` | 1:42: <identifier> expected | 1:28: illegal start of type |
| `class A { void f() { final switch (a) { } + 1 x; } }` | 1:42: <identifier> expected | 1:28: illegal start of type |
| `class A { void f() { final switch (a) { }; } }` | 1:42: <identifier> expected | 1:28: illegal start of type |
| `class A { void f() { final switch (a) { } } }` | 1:42: <identifier> expected | 1:28: illegal start of type |
| `class A { void f() { final switch (a) { } = 1; } }` | 1:42: <identifier> expected | 1:28: illegal start of type |
| `class A { void f() { final switch (a) { case 1 -> 2; default -> 3; } x; } }` | formats | 1:28: illegal start of type |
| `class A { void f() { final switch (a) { case 1: yield 2; } x; } }` | formats | 1:28: illegal start of type |
| `class A { void f() { final @A switch (a) { } x; } }` | formats | 1:31: illegal start of type |
| `class A { void f() { @A switch (a) { } x; } }` | formats | 1:25: illegal start of type |
| `class A { void f() { @A final switch (a) { } x; } }` | formats | 1:31: illegal start of type |
| `class A { void f() { @A switch (a) { }; } }` | 1:39: <identifier> expected | 1:25: illegal start of type |
| `class A { void f() { @A(1) switch (a) { } x = 1, y; } }` | formats | 1:28: illegal start of type |
| `class A { void f() { final switch a x; } }` | 1:34: '(' expected | the same |
| `class A { void f() { final switch (a) x; } }` | 1:38: '{' expected | the same |
| `class A { void f() { final switch (a) { x; } }` | 1:41: case, default, or '}' expected | the same |
| `class A { void f() { final switch (final switch (b) { } c) { } x; } }` | 1:36: illegal start of expression | the same |
| `class A { void f() { final switch (a) { } x() { } } }` | 1:44: ';' expected | 1:28: illegal start of type |
| `class A { void f() { final switch (a) { } class B { } } }` | 1:42: <identifier> expected | 1:28: illegal start of type |
| `class A { void f() { switch (a) { } x; } }` | 1:37: not a statement | the same |
| `class A { void f() { final switch (a) { } var; } }` | formats | 1:28: illegal start of type |

for, try:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { for (final switch (a) { } x : b) { } } }` | formats | 1:33: illegal start of type |
| `class A { void f() { for (final switch (a) { } x = 1; ; ) { } } }` | formats | 1:33: illegal start of type |
| `class A { void f() { for (@A switch (a) { } x : b) { } } }` | formats | 1:30: illegal start of type |
| `class A { void f() { for (switch (a) { } x : b) { } } }` | formats | 1:27: not a statement |
| `class A { void f() { for (switch (a) { }; ; ) { } } }` | 1:27: not a statement | the same |
| `class A { void f() { try (final switch (a) { } x = b) { } } }` | formats | 1:33: illegal start of type |
| `class A { void f() { try (@A switch (a) { } x = b) { } } }` | formats | 1:30: illegal start of type |
| `class A { void f() { try (switch (a) { } x = b) { } } }` | formats | 1:27: the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable |
| `class A { void f() { try (switch (a) { }) { } } }` | 1:27: the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable | the same |
| `class A { void f() { try (final switch (a) { }) { } } }` | 1:47: <identifier> expected | 1:33: illegal start of type |

instanceof:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { x = a instanceof switch (a) { }; } }` | formats | 1:39: illegal start of type |
| `class A { void f() { x = a instanceof switch (a) { } b; } }` | formats | 1:39: illegal start of type |
| `class A { void f() { x = a instanceof switch (a) { } && c; } }` | formats | 1:39: illegal start of type |
| `class A { void f() { x = a instanceof switch (a) { } b && c; } }` | formats | 1:39: illegal start of type |
| `class A { void f() { x = a instanceof final switch (a) { } b; } }` | formats | 1:45: illegal start of type |
| `class A { void f() { x = a instanceof final switch (a) { }; } }` | 1:45: modifier final not allowed here | 1:45: illegal start of type |
| `class A { void f() { x = a instanceof @A switch (a) { } b; } }` | formats | 1:42: illegal start of type |
| `class A { void f() { x = a instanceof @A switch (a) { }; } }` | crash: Unexpected type tree: switch (a) { | 1:42: illegal start of type |
| `class A { void f() { x = a instanceof switch (a) { }(B c); } }` | formats | 1:39: illegal start of type |
| `class A { void f() { x = a instanceof switch (a) { }(); } }` | formats | 1:39: illegal start of type |
| `class A { void f() { x = a instanceof switch (a) { }[]; } }` | 1:53: ';' expected | 1:39: illegal start of type |
| `class A { void f() { x = a instanceof switch (a) { }.b; } }` | 1:53: ';' expected | 1:39: illegal start of type |
| `class A { void f() { x = a instanceof switch (a) { }::b; } }` | 1:53: ';' expected | 1:39: illegal start of type |
| `class A { void f() { x = a instanceof switch (a) { }<T>; } }` | 1:56: illegal start of expression | 1:39: illegal start of type |
| `class A { void f() { x = a instanceof switch (a) { } _; } }` | formats | 1:39: illegal start of type |
| `class A { void f() { x = a instanceof switch (a) { } ? b : c; } }` | formats | 1:39: illegal start of type |
| `class A { void f() { x = a instanceof switch (a) { } = c; } }` | formats | 1:39: illegal start of type |
| `class A { void f() { x = a instanceof switch (a) { } + c; } }` | formats | 1:39: illegal start of type |
| `class A { void f() { x = a instanceof switch (a) { } instanceof B; } }` | formats | 1:39: illegal start of type |
| `class A { void f() { x = a instanceof (switch (a) { }); } }` | 1:39: illegal start of type | the same |

nested patterns:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { x = a instanceof R(switch (a) { } b); } }` | formats | 1:41: illegal start of type |
| `class A { void f() { x = a instanceof R(switch (a) { }); } }` | 1:55: <identifier> expected | 1:41: illegal start of type |
| `class A { void f() { x = a instanceof R(final switch (a) { } b); } }` | formats | 1:47: illegal start of type |
| `class A { void f() { x = a instanceof R(@A switch (a) { } b); } }` | formats | 1:44: illegal start of type |
| `class A { void f() { x = a instanceof R(switch (a) { }(B c)); } }` | formats | 1:41: illegal start of type |
| `class A { void f() { x = a instanceof R(switch (a) { } b, C d); } }` | formats | 1:41: illegal start of type |
| `class A { void f() { switch (a) { case switch (b) { } c -> 1; } } }` | 1:54: : or -> expected | the same |
| `class A { void f() { switch (a) { case final switch (b) { } c -> 1; } } }` | 1:66: not a statement | 1:46: illegal start of type |
| `class A { void f() { switch (a) { case R(switch (b) { } c) -> 1; } } }` | 1:56: ')' or ',' expected | the same |
| `class A { void f() { switch (a) { case switch (b) { } -> 1; } } }` | 1:58: not a statement | the same |
| `class A { void f() { switch (a) { case switch (b) { }(C c) -> 1; } } }` | 1:54: : or -> expected | the same |

casts:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { x = (switch (a) { }) b; } }` | 1:42: ';' expected | the same |
| `class A { void f() { x = (switch (a) { }); } }` | formats | the same |
| `class A { void f() { x = (B & switch (a) { }) b; } }` | 1:46: ';' expected | the same |
| `class A { void f() { x = (B<switch (a) { }>) b; } }` | 1:44: illegal start of expression | the same |
| `class A { void f() { x = (int & switch (a) { }) b; } }` | 1:31: '.class' expected | the same |
| `class A { void f() { x = (B[] & switch (a) { }) b; } }` | formats | 1:33: illegal start of type |
| `class A { void f() { x = (B<C> & switch (a) { }) b; } }` | formats | 1:34: illegal start of type |

parameters:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f(switch (a) { } x) { } }` | formats | 1:18: illegal start of type |
| `class A { void f(final switch (a) { } x) { } }` | formats | 1:24: illegal start of type |
| `class A { void f(@A switch (a) { } x) { } }` | formats | 1:21: illegal start of type |
| `class A { void f(switch (a) { }... x) { } }` | crash: Unexpected type tree: switch (a) { | 1:18: illegal start of type |
| `class A { void f(switch (a) { } this) { } }` | formats | 1:18: illegal start of type |
| `class A { void f(switch (a) { } x, B y) { } }` | formats | 1:18: illegal start of type |
| `class A { void f(B y, switch (a) { } x) { } }` | formats | 1:23: illegal start of type |
| `class A { void f(switch (a) { }) { } }` | 1:32: <identifier> expected | 1:18: illegal start of type |
| `class A { void f(switch (a) { }[] x) { } }` | 1:32: <identifier> expected | 1:18: illegal start of type |
| `class A { void f(switch (a) { } x[]) { } }` | formats | 1:18: illegal start of type |
| `class A { A(switch (a) { } x) { } }` | formats | 1:13: illegal start of type |
| `record A(switch (a) { } x) { }` | formats | 1:10: illegal start of type |
| `record A(switch (a) { }... x) { }` | crash: Unexpected type tree: switch (a) { | 1:10: illegal start of type |
| `record A(B b) { A(switch (a) { } x) { } }` | formats | 1:19: illegal start of type |
| `interface A { void f(switch (a) { } x); }` | formats | 1:22: illegal start of type |

fields, methods:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { switch (a) { } x; }` | 1:11: statements not expected outside of methods and initializers | the same |
| `class A { switch (a) { } x = 1, y; }` | 1:11: statements not expected outside of methods and initializers | the same |
| `class A { final switch (a) { } x; }` | 1:17: statements not expected outside of methods and initializers | the same |
| `class A { @A switch (a) { } x; }` | 1:14: statements not expected outside of methods and initializers | the same |
| `class A { switch (a) { } f() { } }` | 1:11: statements not expected outside of methods and initializers | the same |
| `class A { switch (a) { } f(); }` | 1:11: statements not expected outside of methods and initializers | the same |
| `class A { <T> switch (a) { } f() { } }` | formats | 1:15: illegal start of type |
| `class A { switch (a) { }; }` | 1:11: statements not expected outside of methods and initializers | the same |
| `class A { switch (a) { } }` | 1:11: statements not expected outside of methods and initializers | the same |
| `class A { switch (a) { } x }` | 1:11: statements not expected outside of methods and initializers | the same |
| `class A { switch (a) { }[] x; }` | 1:11: statements not expected outside of methods and initializers | the same |
| `class A { switch (a) { } x[]; }` | 1:11: statements not expected outside of methods and initializers | the same |
| `class A { switch (a) { } f()[] { } }` | 1:11: statements not expected outside of methods and initializers | the same |
| `class A { switch (a) { } A() { } }` | 1:11: statements not expected outside of methods and initializers | the same |
| `class A { switch (a) { }() { } }` | 1:11: statements not expected outside of methods and initializers | the same |
| `interface A { switch (a) { } x = 1; }` | 1:15: statements not expected outside of methods and initializers | the same |
| `interface A { default switch (a) { } f() { } }` | 1:23: statements not expected outside of methods and initializers | the same |
| `@interface A { switch (a) { } f() default 1; }` | 1:16: statements not expected outside of methods and initializers | the same |
| `enum A { B; switch (a) { } x; }` | 1:13: statements not expected outside of methods and initializers | the same |
| `record A() { switch (a) { } x; }` | 1:14: statements not expected outside of methods and initializers | the same |
| `record A() { static switch (a) { } x; }` | 1:21: statements not expected outside of methods and initializers | the same |
| `switch (a) { } x;` | formats | 1:1: statements not expected outside of methods and initializers |
| `switch (a) { } f() { }` | formats | 1:1: statements not expected outside of methods and initializers |
| `final switch (a) { } x;` | formats | 1:7: statements not expected outside of methods and initializers |
| `void f() { final switch (a) { } x; }` | formats | 1:18: illegal start of type |
| `class A { static switch (a) { } x; }` | 1:18: statements not expected outside of methods and initializers | the same |
| `class A { static { final switch (a) { } x; } }` | formats | 1:26: illegal start of type |

type arguments:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { B<switch (a) { }> x; }` | formats | 1:13: illegal start of type |
| `class A { B<C, switch (a) { }> x; }` | formats | 1:16: illegal start of type |
| `class A { B<switch (a) { }, C> x; }` | formats | 1:13: illegal start of type |
| `class A { B<? extends switch (a) { }> x; }` | formats | 1:23: illegal start of type |
| `class A { B<? super switch (a) { }> x; }` | formats | 1:21: illegal start of type |
| `class A { B<@A switch (a) { }> x; }` | crash: Unexpected type tree: switch (a) { | 1:16: illegal start of type |
| `class A { B<switch (a) { }>[] x; }` | formats | 1:13: illegal start of type |
| `class A { B<switch (a) { }>.C x; }` | formats | 1:13: illegal start of type |
| `class A { B<C<switch (a) { }>> x; }` | formats | 1:15: illegal start of type |
| `class A { B<switch (a) { }[]> x; }` | 1:27: > or ',' expected | 1:13: illegal start of type |
| `class A { B<switch (a) { }.c> x; }` | 1:27: > or ',' expected | 1:13: illegal start of type |
| `class A { void f() { B<switch (a) { }> x; } }` | formats | 1:24: illegal start of type |
| `class A { void f() { final B<switch (a) { }> x; } }` | formats | 1:30: illegal start of type |
| `class A { void f() { a.<switch (a) { }>f(); } }` | formats | 1:25: illegal start of type |
| `class A { void f() { a.<B, switch (a) { }>f(); } }` | formats | 1:28: illegal start of type |
| `class A { void f() { new <switch (a) { }>B(); } }` | formats | 1:27: illegal start of type |
| `class A { void f() { new B<switch (a) { }>(); } }` | formats | 1:28: illegal start of type |
| `class A { void f() { x = B::<switch (a) { }>f; } }` | formats | 1:30: illegal start of type |
| `class A { void f() { x = B<switch (a) { }>::f; } }` | 1:43: illegal start of expression | the same |
| `class A { void f() { this.<switch (a) { }>f(); } }` | formats | 1:28: illegal start of type |
| `class A { void f() { <switch (a) { }>this(); } }` | formats | 1:23: illegal start of type |
| `class A { void f() { x = (B<switch (a) { }>) y; } }` | 1:44: illegal start of expression | the same |
| `class A { void f() { x = y instanceof B<switch (a) { }>; } }` | formats | 1:41: illegal start of type |
| `class A { void f() { x = y instanceof B<switch (a) { }> z; } }` | formats | 1:41: illegal start of type |
| `class A { void f() { x = new B<switch (a) { }>[1]; } }` | formats | 1:32: illegal start of type |
| `class A { void f(B<switch (a) { }> x) { } }` | formats | 1:20: illegal start of type |
| `class A { B<switch (a) { }> f() { } }` | formats | 1:13: illegal start of type |
| `class A extends B<switch (a) { }> { }` | formats | 1:19: illegal start of type |
| `class A { void f() { x = (B<switch (a) { }> y) -> 1; } }` | 1:47: ';' expected | the same |
| `class A { void f() { x = a.new B<switch (a) { }>(); } }` | formats | 1:34: illegal start of type |

bounds, throws, extends, implements, permits:

| source | oracle | jeer |
| --- | --- | --- |
| `class A<T extends switch (a) { }> { }` | formats | 1:19: illegal start of type |
| `class A<T extends B & switch (a) { }> { }` | formats | 1:23: illegal start of type |
| `class A { <T extends switch (a) { }> void f() { } }` | formats | 1:22: illegal start of type |
| `class A { void f() throws switch (a) { } { } }` | 1:26: <identifier> expected | the same |
| `class A extends switch (a) { } { }` | formats | 1:17: illegal start of type |
| `class A implements switch (a) { } { }` | formats | 1:20: illegal start of type |
| `class A implements B, switch (a) { } { }` | formats | 1:23: illegal start of type |
| `interface A extends switch (a) { } { }` | formats | 1:21: illegal start of type |
| `interface A extends B, switch (a) { } { }` | formats | 1:24: illegal start of type |
| `enum A implements switch (a) { } { }` | formats | 1:19: illegal start of type |
| `record A() implements switch (a) { } { }` | formats | 1:23: illegal start of type |
| `class A permits switch (a) { } { }` | 1:9: invalid permits clause | 1:9: invalid permits clause (...) |
| `sealed class A permits B, switch (a) { } { }` | 1:26: <identifier> expected | the same |

catch:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { try { } catch (switch (a) { } x) { } } }` | formats | 1:37: illegal start of type |
| `class A { void f() { try { } catch (final switch (a) { } x) { } } }` | formats | 1:43: illegal start of type |
| `class A { void f() { try { } catch (B \| switch (a) { } x) { } } }` | formats | 1:41: illegal start of type |
| `class A { void f() { try { } catch (switch (a) { } \| B x) { } } }` | formats | 1:37: illegal start of type |
| `class A { void f() { try { } catch (@A switch (a) { } x) { } } }` | formats | 1:40: illegal start of type |

creators:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { x = new switch (a) { }(); } }` | 1:29: <identifier> expected | the same |
| `class A { void f() { x = new switch (a) { }[1]; } }` | 1:29: <identifier> expected | the same |
| `class A { void f() { x = new @A switch (a) { }(); } }` | 1:32: <identifier> expected | the same |

lambda parameters:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { x = (switch (a) { } y) -> 1; } }` | 1:41: ')' expected | the same |
| `class A { void f() { x = (final switch (a) { } y) -> 1; } }` | formats | 1:33: illegal start of type |
| `class A { void f() { x = (@A switch (a) { } y) -> 1; } }` | 1:27: illegal start of expression | the same |
| `class A { void f() { x = (B z, switch (a) { } y) -> 1; } }` | formats | 1:32: illegal start of type |
| `class A { void f() { x = (final B z, switch (a) { } y) -> 1; } }` | formats | 1:38: illegal start of type |
| `class A { void f() { x = (final switch (a) { }... y) -> 1; } }` | crash: Unexpected type tree: switch (a) { | 1:33: illegal start of type |
| `class A { void f() { x = (final switch (a) { } y, z) -> 1; } }` | 1:26: invalid lambda parameter declaration | 1:33: illegal start of type |

other:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { x = switch (a) { }.class; } }` | 1:40: ';' expected | the same |
| `class A { void f() { x = switch (a) { }[].class; } }` | 1:40: ';' expected | the same |
| `class A { void f() { x = switch (a) { }::f; } }` | 1:40: ';' expected | the same |
| `class A { void f() { x = (switch (a) { })::f; } }` | formats | the same |
| `class A { @B(switch (a) { }) int x; }` | formats | the same |
| `class A { void f() { x = new B[] @A switch (a) { }; } }` | 1:34: illegal start of expression | the same |
| `import switch (a) { };` | 1:7: <identifier> expected | the same |
| `package switch (a) { };` | 1:8: <identifier> expected | the same |
| `class A { void f() { x = B.@A switch (a) { }; } }` | 1:28: <identifier> expected | the same |
| `class A { B.switch (a) { } x; }` | 1:13: <identifier> expected | the same |
| `class A { B.@C switch (a) { } x; }` | 1:15: <identifier> expected | the same |
| `class A { @B switch (a) { }.C x; }` | 1:14: statements not expected outside of methods and initializers | the same |
| `class A { void f() { x = @A switch (a) { }; } }` | 1:26: illegal start of expression | the same |
| `class A { void f() { x = a instanceof B<?>.switch (a) { }; } }` | 1:44: <identifier> expected | the same |

In a generated set of 7,936 sources (a whole or broken switch expression, with what may stand behind it, at 286 places) 2,582 differ after the first slice: the oracle formats 727 of them, 146 are the crash, and the rest have their error behind the switch expression.

## Done when
- Every row that the oracle formats has an oracle fixture in gjf, except the two that 217z78 has (a switch expression right behind `for (` and `try (`), and the rows of 217z3c for `unused-imports` have one there
- Every rejection has its message, line and column in a small test, and every crash its message
- No generated source and no fixture text that agrees with the oracle today differs
- `Untyped` refuses no well-formed switch expression any more, and the `Deref` that 217z3b added for `src/gjf` is gone
- No nesting shape takes more stack, ordinary sources are parsed no more slowly, and a switch expression nested in the type of its own cases stays linear
- The dev corpus still matches every file, and every fixture passes
