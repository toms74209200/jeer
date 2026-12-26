#!/bin/bash
set -u

root=$(git rev-parse --show-toplevel) || exit 2
cd "$root" || exit 2
cargo build --quiet --release --bin jeer || exit 1
bin="$root/target/release/jeer"
work=$(mktemp -d) || exit 2
trap 'rm -rf "$work"' EXIT

shapes='nest chain binary blocks locals labels elses loops tries switches yields annotations classes local-classes lambdas generics block-lambdas conditionals arguments annotated-dimensions case-labels annotated-segments'
generate() {
	python3 -I - "$1" "$2" "$3" <<'PY'
import sys
shape, n, path = sys.argv[1], int(sys.argv[2]), sys.argv[3]
body = {
    "nest": "class A { int x = " + "(" * n + "1" + ")" * n + "; }",
    "chain": "class A { void f() { a" + ".b(c)" * n + "; } }",
    "binary": "class A { int x = 1" + " + 1" * n + "; }",
    "blocks": "class A { void f() " + "{ if (a) " * n + "{}" + " }" * n + " }",
    "locals": "class A { void f() " + "{ int x = 1; " * n + "}" * n + " }",
    "labels": "class A { void f() { " + "a: " * n + "; } }",
    "elses": "class A { void f() { " + "if (a) {} else " * n + "{} } }",
    "loops": "class A { void f() { " + "while (a) for (;;) " * n + "; } }",
    "tries": "class A { void f() " + "{ try " * n + "{}" + " finally {} }" * n + " }",
    "switches": "class A { void f() { " + "switch (a) { default -> { " * n + " } }" * n + " } }",
    "yields": "class A { int x = " + "switch (a) { default -> " * n + "1" + "; }" * n + "; }",
    "annotations": "@A(" + "@A(x = {" * n + "1" + "})" * n + ") class A {}",
    "classes": "class A { " + "class B { " * n + "}" * n + " }",
    "local-classes": "class A { void f() { " + "class B { void f() { " * n + "} }" * n + " } }",
    "lambdas": "class A { R r = " + "x -> " * n + "1; }",
    "generics": "class A { " + "List<" * n + "A" + ">" * n + " x; }",
    "block-lambdas": "class A { void f() { " + "f(() -> { " * n + "}); " * n + "} }",
    "conditionals": "class A { void f() { x = " + "a ? (" * n + "c" + ") : d" * n + "; } }",
    "arguments": "class A { void f() { x = " + "f(a, (" * n + "c" + "))" * n + "; } }",
    "annotated-dimensions": "class A { void f(" + "int a @X(new A() { void f(" * n + "int a" + ") {} }) []" * n + ") {} }",
    "case-labels": "class A { void f() { switch (a) { case " + "1, " * n + "1 -> {} } } }",
    "annotated-segments": "class A { " + "A.@X(new A() { " * n + "A.B a;" + " }) B a;" * n + " }",
}[shape]
open(path, "w").write(body)
PY
}
fastest() {
	best=''
	for _ in 1 2 3; do
		start=$(date +%s%N)
		"$bin" --stdin --profile cst-roundtrip <"$1" >/dev/null 2>&1 || return 1
		elapsed=$(($(date +%s%N) - start))
		[ -z "$best" ] || [ "$elapsed" -lt "$best" ] && best=$elapsed
	done
	echo "$best"
}

failures=0
for shape in $shapes; do
	generate "$shape" 4000 "$work/small.java" || exit 2
	generate "$shape" 16000 "$work/large.java" || exit 2
	small=$(fastest "$work/small.java") || { echo "FAIL $shape: does not parse"; failures=$((failures + 1)); continue; }
	large=$(fastest "$work/large.java") || { echo "FAIL $shape: does not parse"; failures=$((failures + 1)); continue; }
	ratio=$(awk -v s="$small" -v l="$large" 'BEGIN { printf "%.1f", l / (s > 0 ? s : 1) }')
	echo "$shape: 4x the input takes ${ratio}x the time"
	awk -v r="$ratio" 'BEGIN { exit !(r > 8) }' && { echo "FAIL $shape: superlinear"; failures=$((failures + 1)); }
done
[ $failures -eq 0 ]
