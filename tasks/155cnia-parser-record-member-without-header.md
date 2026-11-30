# Read `record` before a member's name as a record declaration as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's classOrInterfaceBodyDeclaration takes `record` followed by a name as a record declaration (isRecordStart), so a member `record x;` is a record whose header is missing: `'(' expected`. jeer reads a record only when `(` or `<` follows the name, and otherwise reads `record` as a field's type, which task 155cni reports as `'record' is not allowed here`. Found in task 155cni, oracle against jeer, in a class body:
- `record\n x;`: `L3 ... '(' expected` against jeer's `2:3: 'record' is not allowed here`

The spelling `'(' expected` is task 155j's: `Parser::expect` gives it as `Punct(LParen) expected` at every site.

## Done when
- Oracle fixtures, added in a fixtures task first, cover the case above across a newline and a comment, and pass
- The parser reports it as the missing `(` of a record header, at javac's line
