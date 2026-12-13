# Find a typed node's input tokens without a deferral

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

`actual_size` (`src/gjf/visitor.rs`) and `actual_column` (`src/gjf/visitor/expressions.rs`) find the input tokens around a typed node's position by `partition_point` and return `Unformatted::Deferred` when none is found, and the dotted chain visit returns it for an `Opening::Anonymous` whose first link has no dot. The positions always come from a typed node's own tokens and the anonymous opening always has a dotted first link, so no parsed input reaches these deferrals: no gjf fixture input or dev corpus file is deferred.

## Done when
- These visits read the input token of a typed token, and the first link of an anonymous opening, through types that cannot miss, and none of them returns `Unformatted::Deferred`; if one needs a type from another context, this task is sliced instead
- Every new function that computes a value has a white-box test per shape
- Every gjf and gjf-reflow fixture and the dev corpus pass
