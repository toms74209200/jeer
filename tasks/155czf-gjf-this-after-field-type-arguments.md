# Reject this after a field's type arguments as google-java-format does

Bounded context: `gjf` (`src/gjf/`).

javac accepts `a.<T>b.this`: its term3 identifier loop keeps `<T>` for the next iteration, and the DOT case that reads `this` reads new type arguments first, so the saved ones are dropped. google-java-format then rejects the tree with its token check. jeer's parser accepts it as javac does, and its gjf overflows its stack on the tree. Found in task 155czd, oracle against jeer:
- `x = a.<T>b.` then `this;` on the next line, in a method body: `L3 ... expected token: '<'; generated b instead` against jeer's `thread '<unknown>' has overflowed its stack`

## Done when
- Oracle fixtures, added in a fixtures task first, cover the case above across a newline and a comment, and pass
- jeer's gjf rejects it with google-java-format's message at its line, and never overflows its stack on it
