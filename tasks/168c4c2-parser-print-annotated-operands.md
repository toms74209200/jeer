# Print annotated method reference operands

Bounded context: `parser` (`src/parser/`). After task 168c4c1.

The printer in `src/parser/pretty.rs` gives up (`Unprinted`) on an annotated operand (`Operand::Annotated`, `@B B::m`), so gjf defers an annotation of an annotated qualifier that holds one, and the parser reports `illegal start of expression` for an annotated `instanceof` type tree followed by one instead of the crash. javac puts the annotations on the reference's qualifier as an annotated type, and Pretty prints it after the selected expression when the qualifier is a select (`x.@B y`), between the element type and the brackets when it is an array type (`B @B []`), and before the qualifier otherwise. The printer reads the operand's split (`AnnotatedReference`), not the boxed operand, which task 168b4g4 removes. GJF on JDK 25 rejects:

- `a.@A(x + @B B::m) b();`, at line 3: `java.lang.AssertionError: a.@A(x + @B B::m) b (...)`
- with `x = a instanceof @A B<T>[]::m + <operand>;`, `LINE_UNDEFINED` and `Unexpected type tree: B<T>[]::m + <printed> (...)`, where `<operand>` and `<printed>` are: `@C C::m` and `@C C::m`; `@C @D C::m` and `@C @D C::m`; `@C C[]::m` and `C @C []::m`; `@C String[][]::new` and `String @C [][]::new`; `@C C<T>[]::m` and `C<T> @C []::m`; `@C C<T>::m` and `@C C<T>::m`; `@C x.Y<T>::m` and `@C x.Y<T>::m`; `@C x.y::<T>m` and `x.@C y::<T>m`; `@C x.y.z::m` and `x.y.@C z::m`; `@C super::m` and `@C super::m`; `@C X.super::m` and `X.@C super::m`; `@C this::m` and `@C this::m`; `@C x.y()::m` and `@C x.y()::m`; `@C x.y().z::m` and `x.y().@C z::m`

## Done when
- The printer prints an annotated operand as javac's Pretty does, reading only its split, and the white-box case in `src/parser/pretty.rs` that expects `Err(Unprinted)` for `@A(x + @B B::m)` expects the printed text
- The gjf rejections above are pinned by oracle fixtures in the rejected tables
- Every fixture and the dev corpus pass
