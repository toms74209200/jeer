# Keep the import when a comment is opened on the line of every import

Bounded context: `steps` (`src/steps/import_order.rs`). Prerequisite: none.

The import order step skips an import on whose line a comment is opened that does not end there. When it skips every import of the file, the oracle returns the text as it is. jeer writes the empty block in place of the lines of the imports, so the import is lost.

Measured at master 04fb96904 with the profile import-order. A `\n` stands for a line break:

| source | oracle | jeer |
| --- | --- | --- |
| `import a.b; /* c\nd */\nclass C { }\n` | the source | `d */\nclass C { }\n` |
| `import a. /* c\nd */ b;\n` | the source | `d */ b;\n` |
| `import a. /* c\nd */ b;\nclass C { }\n` | the source | `d */ b;\nclass C { }\n` |
| `package p;\nimport a.b; /* c\n */ import a.a;\n` | the source | `package p;\n */ import a.a;\n` |
| `import a.b; // c /*\nclass C { }\n` | the source | `class C { }\n` |
| `import a.b; /* c */\nclass C { }\n` | the source | the same |
| `import a.c;\nimport a.b; /* c\n */\nclass C { }\n` | the source | the same |
| `import a.b; /* c\n */\nimport a.a;\n` | the source | the same |
| `import /* c\nd */ a.b;\nclass C { }\n` | the source | the same |

The profile import-order-newline differs in the same way.

`apply` returns the text unchanged for one group of imports that is sorted already. Without any import there is no group, so it goes on to write the block. Read the sorter of the pinned Spotless before the change.

## Done when
- Every row comes out as the oracle's, pinned by small tests and by one oracle fixture in the import-order table
- No generated source and no prefix of a fixture that agrees with the oracle today differs
- The dev corpus still matches every file, and every fixture passes
