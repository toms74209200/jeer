# Keep annotations after type parameters on an array return type's line

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

GJF's visitMethod writes the annotations javac moves from after a method's type parameters (annosAfterParams) on the return type's line. gjf's typed method visit (task 168a3) does so for a primitive, void or class return type, but an array return type holds those annotations inside its element type, so `class A { <T> @Q int[] m() { return null; } }` with a newline after `<T>` still defers. Found in the review of task 168a3.

## Done when
- An oracle fixture for an array return type after type parameters and an annotation, across a newline, is added in a fixtures task first and passes
- Every fixture and the dev corpus pass
