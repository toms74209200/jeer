#!/bin/sh
# strace cuts a string that a call returns at 32 characters, too short to tell where the path of /proc/self/exe leads
exec strace -f -qq -s 4096 -e trace=%file,%network,%process -o "$TRACE_DIR/$(basename "$1").$$.trace" "$@"
