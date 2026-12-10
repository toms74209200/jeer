# Keep a type rest beside the types of casts and patterns

Bounded context: `parser` (`src/parser/`). Second of the staged tasks 168b8f1-168b8f4, after task 168b8f1. The grammar does not change: every rest added here is empty until task 168b8f4.

javac reads a cast's type and bounds with parseIntersectionType(pos, parseType()) (JavacParser 1456, 1072-1084), and a pattern's type with parseType, so a type that selects members of a primitive type (`int.x`) is read there as in a type argument (`Finished(TYPE_OR_VOID)`, an `ArgumentType`). This task adds that form beside the one gjf reads:
- `Cast.ty` and `Cast.bounds` hold `Unrestricted<ArgumentType>`, built from `UNRESTRICTED_TYPE_OR_VOID` with an empty rest; the projection reads them through `ArgumentType`'s `tree()`. The old form is a trait impl, `AsRef<TypeOrVoid> for Unrestricted<ArgumentType>`, which gjf's reads use unchanged: src/gjf/visitor/primaries.rs:424 and :430 (`typed_type_or_void(cast.ty.as_ref(), ..)`), src/gjf/visitor/pretty.rs:314 (`cast_type(ty.as_ref(), ..)`).
- `Pattern::Binding` and `Pattern::Record` gain `rest: TypeRest`, empty, which the projection reads (`rest.on(ty.tree())`); gjf's patterns compile since task 168b8f1.

On the scratch copy no gjf site breaks; the AsRef impl is read only by gjf, and after task 168b8f3 by nothing until task 168b8f4 removes it (a trait impl, so `scripts/lint.sh` passes on every stage).

## Done when
- The types above hold the new form, the projection reads it, and gjf builds unchanged
- Every fixture and the dev corpus pass, unchanged
