# Format an annotated varargs parameter as google-java-format does

Bounded context: `gjf` (`src/gjf/`).

GJF joins a varargs parameter whose `...` carries type annotations onto one line: `void f(a` then `@A` then `... x) {}`, each on its own line in a class body, formats to `void f(a @A ... x) {}`, while jeer keeps the line breaks before `@A` and `...`. Found in task 155cnc's fixtures task, where the oracle formats it and jeer's output differs.

## Done when
- Oracle fixtures, added in a fixtures task first, cover the parameter split across newlines, and pass
- jeer formats it as GJF does, through GJF's visitor for the varargs parameter
