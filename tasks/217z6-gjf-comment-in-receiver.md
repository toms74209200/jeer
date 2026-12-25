# Put the qualified `this` of a receiver parameter in the level of its expression

Bounded context: `gjf` (`typed_parameter` of `src/gjf/visitor/declarations.rs`).

For `class A { class B { B(A A // d`, a newline and `.this) { } } }`, the oracle indents the `.this` by eight from the name before it, while jeer indents it by four:

```java
        A
            A // d
                    .this) {}
```

```java
        A
            A // d
                .this) {}
```

GJF's rule: `declareOne` scans the name expression of the receiver, and `A.this` is a member select, so `visitDot` writes it as any other chain of names. `visitDotWithPrefix` or `visitRegularDot` opens a level with `plusFour` around it. The arm of `typed_parameter` for `Named::Receiver` writes the name, the `.` and the `this` as bare tokens with no level.

Measured at master 77967d28, with the qualifiers `A`, `a`, `Outer`, `outer`, `OUTER`, `outerThing` and names of 40 and 44 letters, with no modifier, with `@X` and with `final`, alone and before a second parameter:

| source | jeer |
| --- | --- |
| a line comment, a javadoc comment, or a block comment on its own line, before the `.` | differs for every qualifier |
| the same comments before the `this` | differs for every qualifier |
| a block comment of two lines before the `.` or after the `this`, on the line of the token | differs for the two long names |
| the same comments between the type and the name | agrees |
| the receiver `this` of a method, without a qualifier | agrees |
| no comment | agrees |

A throwaway change that writes the qualified name through `dotted` made every row agree.

## Done when
- Each row that differs gives the oracle's output for each qualifier
- Oracle fixtures of our own in the gjf table cover a comment before the `.` and before the `this` of a receiver, for a qualifier in upper camel case and for one in lower case, and white-box tests check the levels of the receiver with and without a qualifier
- The dev corpus still matches every file, and every fixture passes
