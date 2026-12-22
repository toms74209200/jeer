#!/bin/bash
set -u

version=3.24.0-3
sha256=0359e30820ccee7ee5c8d4c951ca276e3978b18f157d71bd77981de05b344907
url=https://snapshot.debian.org/file/00abc56f6ac2554e0576b48b387fcb6570bc739a

root=$(git rev-parse --show-toplevel) || exit 2
dir="$root/out/tools/valgrind-$version"
if [ ! -x "$dir/usr/bin/valgrind.bin" ]; then
	[ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] || { echo "valgrind: only the amd64 package is pinned, this is $(uname -s)-$(uname -m)" >&2; exit 2; }
	mkdir -p "$root/out/tools" || exit 2
	fetched=$(mktemp -d "$root/out/tools/valgrind.XXXXXX") || exit 2
	trap 'rm -rf "$fetched"' EXIT
	curl --fail --silent --show-error --location --output "$fetched/valgrind.deb" "$url" || exit 2
	echo "$sha256  $fetched/valgrind.deb" | sha256sum --check --quiet >&2 || exit 2
	dpkg-deb --extract "$fetched/valgrind.deb" "$fetched/root" || exit 2
	mv "$fetched/root" "$dir" || exit 2
	rm -rf "$fetched"
	trap - EXIT
fi
VALGRIND_LIB="$dir/usr/libexec/valgrind" exec "$dir/usr/bin/valgrind.bin" "$@"
