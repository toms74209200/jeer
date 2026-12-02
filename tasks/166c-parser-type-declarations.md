# Read type declarations

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Classes, interfaces, enums (javac's enumBody), records (their headers; compact constructors are members, task 166d's), annotation types, their bodies, and type parameters. Cut from task 166; after tasks 166a and 166b, through whose modifiers it reads and from whose top level it is reached, and before task 166d, whose members its bodies read (bridged to the first parser until it lands). The first parser's `type_declaration`, `class_body`, `enum_body`, `record_header`, `type_parameters`, `close_angle`, and `qualified_name` with `name` (which `permits` reads, left by task 166a) go, and the bridges to them read them through the combinators: task 165a's local class (`LOCAL_CLASS` in src/parser/blocks.rs) and an anonymous class's body (`BODY` in src/parser/creators.rs).

## Done when
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures named above are gone
- Every fixture and the dev corpus pass
- The parse-scaling check passes on deep nesting of type declarations (nested and local classes), and docs/design.md §8.6's recursion item records how nesting is read
