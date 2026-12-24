import os
import sys

corpus, oracle, role = sys.argv[1:4]
# The benchmark measures the last file of every so many by size.
EVERY = 50

names = [
    os.path.relpath(os.path.join(directory, name), corpus)
    for directory, _, names in os.walk(corpus)
    for name in names
    if name.endswith(".java")
]
accepted = sorted(
    (name for name in names if os.path.exists(os.path.join(oracle, name))),
    key=lambda name: (os.path.getsize(os.path.join(corpus, name)), name),
)
match role:
    case "accepted":
        chosen = accepted
    case "measured":
        chosen = accepted[EVERY - 1 :: EVERY]
    case _:
        sys.exit("corpus-files: no such files: " + role)
if not chosen:
    sys.exit("corpus-files: no %s file in %s" % (role, corpus))
print("\n".join(chosen))
