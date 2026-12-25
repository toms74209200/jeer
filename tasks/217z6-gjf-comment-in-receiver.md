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

`visitFormals` also calls `declareOne` for the receiver with an empty `typeWithDims`, so the type is scanned alone. `typed_parameter` writes it as the type of any other parameter, with the level of the dimensions even when there are none. After a line comment on the line of the type, `OpsBuilder.build` drops the break before the name only without that level, so the tag of the break stays unset and the level around the name gets no indentation. This shows as soon as the name has a level of its own: for `class A { class B { B(A // d`, a newline, `A // e`, a newline and `.this) { } } }` the oracle indents the `.this` by four from the name before it.

Measured at master 77967d28, and again at 20ef44dc, with the qualifiers `A`, `a`, `Outer`, `outer`, `OUTER`, `outerThing` and names of 40 and 44 letters, with no modifier, with `@X` and with `final`, alone and before a second parameter:

| source | jeer |
| --- | --- |
| a line comment, a javadoc comment, or a block comment on its own line, before the `.` | differs for every qualifier |
| the same comments before the `this` | differs for every qualifier |
| a block comment of two lines before the `.` or after the `this`, on the line of the token | differs for the two long names |
| the same comments between the type and the name | agrees |
| a line comment between the type and the name, with one of the comments above before the `.` or the `this` | agrees only by chance: the missing level of the name hides the level of the type |
| the receiver `this` of a method, without a qualifier | agrees |
| no comment, with a qualifier that fits on its line | agrees |
| no comment, with a qualifier too long for its line before `.this` | differs |

A throwaway change that writes the qualified name through `dotted` made every row agree except the line comment after the type, which also needs the type without the level of its dimensions.

## Done when
- Each row that differs gives the oracle's output for each qualifier
- Oracle fixtures of our own in the gjf table cover a comment before the `.` and before the `this` of a receiver, for a qualifier in upper camel case and for one in lower case, a line comment after the type, and a qualifier too long for its line, and white-box tests check the levels of the receiver with and without a qualifier
- The dev corpus still matches every file, and every fixture passes
