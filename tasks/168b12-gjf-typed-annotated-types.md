# Format annotated types from the typed tree

Bounded context: `gjf` (`src/gjf/`). Part of task 168b, after task 167r exposes the parser's expression types.

GJF's JavaInputAstVisitor over the new parser's types, as tasks 168a1 to 168a4 did for declarations and statements: each visit takes the construct's type, hands what it does not visit yet to the `Node` visitor by its token span, and runs on every fixture and the dev corpus from its first commit.

Annotated types (visitAnnotatedType's arms): a base with type annotations, a member of a qualified type with annotations, and a qualified type with type arguments before its last member (`Outer<T>.Inner`). Since this task's first part, the base arm (visitAnnotations, breakToFill, the base) is visited from the type for an annotated primitive, `void`, wildcard and unqualified class type, also as the class of a parameterized type, and a `void` type argument is visited from its type. Left are the qualified ones, which `typed_class_type` still hands to the `Node` visitor, which defers the annotated ones:
- an annotated qualified type, `List<@A a.B>`: javac puts the annotations on the innermost select (insertAnnotationsToMostInner), so GJF visits it as visitDot with an annotated head
- a member with annotations, `List<a.@A B>` and `List<a.@A B<C>>`: visitAnnotatedType's MemberSelect arm (the qualifier, `.`, visitAnnotations, breakToFill, the name)
- a qualified type with type arguments before its last member, `Outer<T>.Inner` and `List<Outer<T>.Inner>`: visitMemberSelect's visitDot over a parameterized type
- the cases above in the class type of a class instance creation (`new a.@A B()`, `new @A a.B()`, `new A<T>.B()`), which the typed creator visits hand to `typed_class_type` since task 168b4 (`new B<@A void>()` and an unqualified annotated creator are visited typed)

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first, and the fixtures above pass with their skip markers deleted, each rejected one with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every annotated type, qualified type with type arguments before its last member (`Outer<T>.Inner`, `List<Outer<T>.Inner>`) and `void` type argument (`List<void>`) the typed visitor reaches from its parent's type is visited from its own type, with no deferral: from the typed statements and declarations, and from the constructs the other tasks of 168b port; one inside a construct still handed to the `Node` visitor is reached when the task that ports that construct is done
- Every fixture and the dev corpus pass
