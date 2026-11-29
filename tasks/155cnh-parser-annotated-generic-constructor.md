# Report annotations after a constructor's type parameters as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac reads a member's type after its type parameters, so an annotation followed by the class name and `(` there is reported as `illegal start of type`. jeer reads it as a constructor's annotation and reports `<identifier> expected`. Found in task 155cnc's review, oracle against jeer:
- `class Ma { <T> @Q Ma() {} }`: `L1 ... illegal start of type` against `1:21: <identifier> expected`

## Done when
- Oracle fixtures, added in a fixtures task first, cover the case across a newline and a comment, and pass
- The parser reports it with javac's message at javac's line
