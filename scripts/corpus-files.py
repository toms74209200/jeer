import os
import sys

corpus, oracle, role = sys.argv[1:4]
# The benchmark measures the last file of every so many by size, and the file in the middle trains the profile.
EVERY = 50


def content(name):
    with open(os.path.join(corpus, name), "rb") as file:
        return file.read()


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
measured = accepted[EVERY - 1 :: EVERY]
match role:
    case "accepted":
        chosen = accepted
    case "measured":
        chosen = measured
    case "training":
        # The corpus holds copies: a file is out when a measured one reads the same.
        read = {content(name) for name in measured}
        chosen = [name for name in accepted[EVERY // 2 - 1 :: EVERY] if content(name) not in read]
    case _:
        sys.exit("corpus-files: no such files: " + role)
if not chosen:
    sys.exit("corpus-files: no %s file in %s" % (role, corpus))
print("\n".join(chosen))
