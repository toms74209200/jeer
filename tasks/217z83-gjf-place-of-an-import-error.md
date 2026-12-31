# Report an import that the oracle cannot read without a place

Bounded context: `gjf`. Prerequisite: none. Both refuse every source of the table; only the place and the end of the message differ. The profile unused-imports accepts them in both.

The import orderer of google-java-format throws a `FormatterException` that carries no diagnostic. Spotless reports it without a line, and since the text it cuts goes on behind the message, ` (...)` stands behind it even when the message is one line. jeer gives the place 1:1 and adds ` (...)` only when the message has several lines.

Measured with the profile gjf at the head of 217z47f. A backslash with an n stands for a line feed:

| source | oracle | jeer |
| --- | --- | --- |
| `import /* a */ a.B;\nclass A { B b; }` | no line, Unexpected token after import: /* a */ (...) | 1:1 Unexpected token after import: /* a */ |
| `import static /* a */ a.B.c;\nclass A { int b = c; }` | no line, Unexpected token after import: /* a */ (...) | 1:1 Unexpected token after import: /* a */ |
| `package p;\n\nimport a./* c */B;\nclass A { B b; }` | no line, Could not parse imported name, at:  (...) | 1:1 Could not parse imported name, at:  (...) |
| `import a.1;\nclass A { B b; }` | line 1, '.' expected | the same |

Find out first how jeer reports the other messages without a place, and whether 1:1 is what the command line prints for all of them on purpose: then only the ` (...)` is left to do.

## Done when
- Every row is reported as the oracle does, or the place is written down as chosen, pinned by small tests, with an oracle fixture
- No generated source that agrees with the oracle today differs
- The dev corpus still matches every file, and every fixture passes
