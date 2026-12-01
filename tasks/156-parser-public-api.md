# Decide what the parser hands to other contexts

Bounded context: `parser` (its public API, §7.1 of docs/design.md).

docs/design.md §8 holds the grammar as typed combinators and keeps comments, blank lines and layout in the lexer's token stream (§8.5), but leaves open what the parser hands to other contexts (§8.6). These places still name a lossless CST: the §7 diagram (`[Parser] ── lossless CST`, `[Formatter] CST → Doc IR`), §7.1's parser row (`Node`, `NodeKind`, `Element`), §10's CST node count span attribute, `.shampoo/policies/structure.toml` (source text → tokens → CST), `.shampoo/rules/roundtrip.toml` (the syntax tree reproduces the file byte for byte), `.shampoo/rules/diff-coverage.toml` (its exemption for a CST shape the parser never builds), and `tasks/203-trace-parser.md` (the parse span's CST node count). Found in the review of the parser design.

## Done when
- docs/design.md §7.1 names what `parse` returns to other contexts and how a tree is joined to the lexer's token stream, and §8.6 no longer lists it as open
- Every place listed above names what §7.1 now names, or is removed with what it checked moved to where §7.1 places it
