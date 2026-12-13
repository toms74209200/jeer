#!/bin/bash
set -u

root=$(git rev-parse --show-toplevel) || exit 2
java_major=$(java -XshowSettings:properties -version 2>&1 | sed -n 's/^ *java.specification.version = //p')
[ "$java_major" = "25" ] || { echo "generate-unicode-identifier-table: needs JDK 25, the oracle's, found ${java_major:-none}" >&2; exit 2; }
table="$root/src/gjf/unused_imports/unicode_identifier_table.rs"
java "$root/tools/unicode-identifier-table/UnicodeIdentifierTable.java" >"$table.tmp" || exit 2
mv "$table.tmp" "$table"
