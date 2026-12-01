# Reject a super call after a field's type arguments as google-java-format does

Bounded context: `gjf` (`src/gjf/`).

javac accepts `a.<T>b.super();`: its term3 identifier loop keeps `<T>` for the next iteration, and the DOT case that reads `super` reads new type arguments first, so the saved ones are dropped. google-java-format prints the field access without them and rejects the tree with its token check. jeer's gjf formats it with `<T>` kept. Found in task 155czf, oracle against jeer:
- `a.<T>b.super();` in a method body: `L3 ... expected token: '<'; generated b instead` against jeer formatting the input unchanged

## Done when
- Oracle fixtures, added in a fixtures task first, cover the case above across a newline and a comment, and pass
- jeer's gjf rejects it with google-java-format's message at its line
