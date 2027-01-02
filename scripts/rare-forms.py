"""Regression set of short sources in rare forms, in tests/fixtures/<profile>/rare-forms/<topic>.txt.

usage (python3 -I scripts/rare-forms.py ...):
  check <jeer>                                  jeer's answers against the set
  unmark <jeer>                                 deletes the marks of the sources jeer answers as the oracle does, then checks
  oracle                                        the set's answers against the oracle
  add <jeer> <profile>/<topic> <file> [<n>]     adds the n (50) sources of a file that bring most forms the set lacks, with
                                                the oracle's answers; the file has one a line, or separated by NUL
  add <jeer> <profile>/<topic> <file> --all     adds every source of the file
  remarked <tree> <tree>                        names the files that mark a source the first tree holds without a mark
  beyond-unmarking <tree> <tree>                names the files that differ in more than deleted marks

A file starts with a "#" line; a blank line ends each entry. The marks at the start of a line:
  <  a line of the source
  >  a line of the formatted text, which ends in a line end unless ">\\" follows
  =  the oracle leaves the source as it is
  !  the refusal: line:column: message, or the message alone where the oracle gives no place
  ~  a known difference: jeer answers otherwise today. Only a new source comes with this mark; the commit of the
     implementation that settles the difference may delete it, and nothing else in the set
A blank and the text follow the mark, or a JSON string where the text holds what a reader would not see.
"""

import collections
import dataclasses
import functools
import heapq
import json
import os
import re
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FIXTURES = os.path.join(ROOT, "tests", "fixtures")
PROFILES = ("gjf", "unused-imports")
CHUNK = 500


def variant(name, *fields):
    return dataclasses.make_dataclass(name, fields, frozen=True)


# An answer is a Text or a Refusal. A place is a pair of the line and the column, or None where there is none.
Text = variant("Text", "text")
Refusal = variant("Refusal", "place", "message")
Entry = variant("Entry", "source", "answer", "known")
# The oracle has no answer to a source for this reason.
Unanswered = variant("Unanswered", "reason")
# What Spotless says of a source beside a Text, with the line or None.
Reported = variant("Reported", "line", "message")
# What tools/refusal-places says of a source.
Accepted = variant("Accepted")
Endless = variant("Endless")
Refused = variant("Refused", "place", "message")
Crashed = variant("Crashed", "name", "message")


class Misuse(Exception):
    pass


def misbehaved(kind, value, trace):
    sys.stderr.write("rare-forms: %s: %s\n" % (kind.__name__, value))
    sys.exit(2)


def read_place(text):
    line, column = text.split(":")
    return int(line), int(column)


def marked(mark, text):
    if not text:
        return mark
    return "%s %s" % (mark, text) if text.isprintable() and not text.endswith(" ") else mark + json.dumps(text)


def unmarked(rest):
    return json.loads(rest) if rest.startswith('"') else rest[1:]


def written(entry):
    lines = ["~"] if entry.known else []
    lines += [marked("<", line) for line in entry.source.split("\n")]
    match entry.answer:
        case Refusal(None, message):
            lines.append(marked("!", message))
        case Refusal((line, column), message):
            lines.append(marked("!", "%d:%d: %s" % (line, column, message)))
        case Text(text) if text == entry.source:
            lines.append("=")
        case Text(text):
            ended = text.endswith("\n")
            lines += [marked(">", line) for line in (text[:-1] if ended else text).split("\n")]
            lines += [] if ended else [">\\"]
    return "\n".join(lines) + "\n"


def read_refusal(text):
    found = re.fullmatch(r"(?:(\d+:\d+): )?(.*)", text, re.S)
    return Refusal(found[1] and read_place(found[1]), found[2])


def read_entry(block, name):
    lines = collections.defaultdict(list)
    for line in block.split("\n"):
        lines[line[0]].append(line[1:])
    source = "\n".join(unmarked(rest) for rest in lines["<"])
    if not lines["<"] or set(lines) - set("<>=!~") or sum(mark in lines for mark in ">=!") != 1:
        raise Misuse("%s: no entry: %s" % (name, block))
    if "!" in lines:
        answer = read_refusal(unmarked(lines["!"][0]))
    elif "=" in lines:
        answer = Text(source)
    else:
        unended = lines[">"][-1] == "\\"
        shown = lines[">"][:-1] if unended else lines[">"]
        answer = Text("\n".join(unmarked(rest) for rest in shown) + ("" if unended else "\n"))
    return Entry(source, answer, "~" in lines)


def read_text(text, path):
    blocks = [block for block in text.strip("\n").split("\n\n") if block]
    head = blocks[0] if blocks and blocks[0].startswith("#") else ""
    return head, [read_entry(block, path) for block in blocks[1 if head else 0 :]]


def write_file(path, head, entries):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="") as file:
        file.write("\n".join([head + "\n"] * bool(head) + [written(entry) for entry in entries]))


def set_directory(profile):
    return os.path.join(FIXTURES, profile, "rare-forms")


def read_set(profile):
    directory = set_directory(profile)
    names = sorted(os.listdir(directory)) if os.path.isdir(directory) else []
    paths = [os.path.join(directory, name) for name in names]
    return {path: read_text(read_source(path), path) for path in paths}


def write_sources(directory, sources):
    for index, source in enumerate(sources):
        with open(os.path.join(directory, "%d.java" % index), "w", encoding="utf-8", newline="") as file:
            file.write(source)


def read_source(path):
    with open(path, encoding="utf-8", newline="") as file:
        return file.read()


def jeer_answers(jeer, profile, sources):
    """One process formats many sources; only where it fails is the one at fault searched."""
    with tempfile.TemporaryDirectory() as directory:
        write_sources(directory, sources)
        try:
            ran = subprocess.run([jeer, "--profile", profile, "."], cwd=directory, capture_output=True, timeout=60)
            failure = None if ran.returncode in (0, 1, 2) else "jeer ends with the status %d" % ran.returncode
        except subprocess.TimeoutExpired:
            failure = "jeer does not end"
        if failure and len(sources) == 1:
            return [Refusal(None, failure)]
        if failure:
            half = len(sources) // 2
            return jeer_answers(jeer, profile, sources[:half]) + jeer_answers(jeer, profile, sources[half:])
        refusals = {
            int(found[1]): read_refusal(found[2])
            for found in re.finditer(r"^jeer: \./(\d+)\.java:(.*)$", ran.stderr.decode(), re.M)
        }
        return [
            refusals.get(index) or Text(read_source(os.path.join(directory, "%d.java" % index)))
            for index in range(len(sources))
        ]


def all_jeer_answers(jeer, profile, sources):
    chunks = [sources[start : start + CHUNK] for start in range(0, len(sources), CHUNK)]
    return [answer for chunk in chunks for answer in jeer_answers(jeer, profile, chunk)]


def formatter_classpath():
    script = os.path.join(ROOT, "tools", "refusal-places", "classpath.init.gradle.kts")
    command = ["./gradlew", "-q", "--console=plain", "-I", script, "formatterClasspath"]
    ran = subprocess.run(command, cwd=os.path.join(ROOT, "oracle"), capture_output=True, timeout=600)
    if ran.returncode != 0:
        raise Misuse("the jars of the oracle: " + ran.stderr.decode()[-2000:])
    return ran.stdout.decode().strip()


def read_placed(line):
    match line.split("\t", 2):
        case ["accepted"]:
            return Accepted()
        case ["endless"]:
            return Endless()
        case ["refused", place, message]:
            return Refused(read_place(place) if place else None, message)
        case ["crashed", name, message]:
            return Crashed(name, message)
        case _:
            raise Misuse("tools/refusal-places says: " + line)


def places(profile, directory):
    """The place and the message of each refusal, which Spotless gives without the column."""
    packages = ("api", "code", "comp", "file", "main", "parser", "tree", "util")
    exports = ["--add-exports=jdk.compiler/com.sun.tools.javac.%s=ALL-UNNAMED" % package for package in packages]
    tool = os.path.join(ROOT, "tools", "refusal-places", "RefusalPlaces.java")
    # A JVM that throws the same exception often leaves its message out without this flag, as Spotless's does at times.
    flags = ["-XX:-OmitStackTraceInFastThrow", *exports]
    command = ["java", *flags, "-cp", formatter_classpath(), tool, profile, directory]
    ran = subprocess.run(command, capture_output=True, timeout=600)
    if ran.returncode != 0:
        raise Misuse("the places of the refusals: " + ran.stderr.decode()[-2000:])
    return [read_placed(line) for line in ran.stdout.decode().split("\n")[:-1]]


def spotless_answers(profile, directory, count):
    """The answers of scripts/oracle.sh: a Text, or what it reports of the refusal."""
    with tempfile.TemporaryDirectory() as out:
        subprocess.run([os.path.join(ROOT, "scripts", "oracle.sh"), profile, directory, out], check=True, timeout=600)
        answers = []
        for index in range(count):
            path = os.path.join(out, "%d.java" % index)
            if os.path.exists(path):
                answers.append(Text(read_source(path)))
                continue
            error = re.match(r"(?:L(\d+)|LINE_UNDEFINED) [\w-]+\([^)]*\) (?:error: )?(.*)", read_source(path + ".error"))
            answers.append(Reported(error[1] and int(error[1]), error[2]))
        return answers


def told(placed, spotless):
    """The oracle's answer: that of Spotless, and the column google-java-format gives for the same refusal."""
    match placed, spotless:
        case _, Text():
            return spotless
        case Refused(None, message), Reported(None, whole) if whole.removesuffix(" (...)") == message:
            return Refusal(None, whole)
        case Refused((line, _) as place, message), Reported(at, whole) if at == line and whole.removesuffix(" (...)") == message:
            return Refusal(place, whole)
        case Crashed(name, message), Reported(None, whole) if whole in (message + " (...)", name + " (...)"):
            return Refusal(None, message + " (...)")
        case _:
            return Unanswered("Spotless says %s, google-java-format %s" % (spotless, placed))


def oracle_answers(profile, sources):
    """The oracle's answer to each source, or that it has none."""
    if not sources:
        return []
    with tempfile.TemporaryDirectory() as whole, tempfile.TemporaryDirectory() as ending:
        write_sources(whole, sources)
        placed = places(profile, whole)
        ends = [index for index, place in enumerate(placed) if place != Endless()]
        write_sources(ending, [sources[index] for index in ends])
        spotless = dict(zip(ends, spotless_answers(profile, ending, len(ends))))
    unanswered = Unanswered("javac does not end on it")
    return [told(place, spotless[index]) if index in spotless else unanswered for index, place in enumerate(placed)]


WORD = re.compile(
    r'(?P<comment>/\*.*?(?:\*/|\Z)|//[^\r\n]*)|(?P<text>"""(?:\\.|[^\\])*?(?:"""|\Z)|"(?:\\.|[^"\\\r\n])*"?|\'(?:\\.|[^\'\\\r\n])*\'?)'
    r"|(?P<number>\.?\d(?:[eEpP][+-]|[\w.])*)|(?P<name>(?:[^\W\d]|[$\\])[\w$\\]*)|(?P<gap>\s+)"
    r"|(?P<sign>\.\.\.|->|::|\+\+|--|&&|\|\||[-+*/&|^%!=<>]=|.)",
    re.S,
)
ALIKE = {
    alike.split()[0]: alike.split()
    for alike in (
        "int boolean byte char double float long short",
        "public private protected static abstract native strictfp synchronized transient volatile",
        "while do for",
        "break continue",
        "throw return assert",
        "true false null",
        "goto const",
        "open opens exports provides requires to uses with transitive module",
        "* / % ^ | || && == != <= >=",
        "= += -= *= /= &= |= ^= %=",
        "+ -",
        "++ --",
        "! ~",
    )
}
WORDS = "case catch class default else enum extends final finally if implements import instanceof interface new package super switch this throws try void _ var yield record sealed non permits when"
CLASSES = {word: word for word in WORDS.split()} | {word: name for name, words in ALIKE.items() for word in words}


def word_class(kind, text):
    match kind:
        case "comment":
            return text[:3] if text[2:3] in ("/", "*") else text[:2]
        case "text":
            return text[:3] if text.startswith('"""') else text[0]
        case "number":
            return kind
        case "name" if "\\" in text or not text.isascii():
            return "escaped" if "\\" in text else "foreign"
        case "name":
            return CLASSES.get(text, kind)
        case _:
            return CLASSES.get(text, text) if text.isascii() and text.isprintable() else "odd"


def letter_class(run):
    if run.isspace():
        return "\n" if "\n" in run else "\t" if "\t" in run else " "
    return "a" if run.isalpha() else "1" if run.isdigit() else run if run.isascii() else "odd"


def forms(profile, source, refusal, known):
    """What tells a source from the others: pairs of neighbouring words, of the runs inside a comment or a literal, and
    a refusal with the words around it. What stands behind a refusal does not count."""
    match refusal:
        case Refusal((line, column), _):
            end = sum(len(text) + 1 for text in source.split("\n")[: line - 1]) + column - 1
        case _:
            end = len(source)
    words, runs, before = [None], set(), 0
    for word in WORD.finditer(source):
        if word.lastgroup == "gap":
            continue
        words.append(word_class(word.lastgroup, word[0]))
        if word.start() > end:
            break
        before += 1
        if word.lastgroup in ("comment", "text", "number"):
            inner = [letter_class(run) for run in re.findall(r"[^\W\d_]+|\d+|\s+|.", word[0], re.S)]
            runs.update((words[-1], *pair) for pair in zip(inner, inner[1:] + [None]))
    words.append(None)
    pairs = set(zip(words, words[1:]))
    if refusal:
        pairs.add((re.sub(r"\d+", "1", re.split("[:;] ", refusal.message)[0]), *words[max(before - 1, 0) : before + 2]))
    return {(profile, known, form) for form in pairs | runs}


def shown(path):
    return os.path.relpath(path, ROOT)


def unmark(jeer):
    """Deletes the marks of the sources jeer answers as the oracle does."""
    for profile in PROFILES:
        for path, (head, entries) in read_set(profile).items():
            answers = all_jeer_answers(jeer, profile, [entry.source for entry in entries])
            known = [entry.known and answer != entry.answer for entry, answer in zip(entries, answers)]
            write_file(path, head, [dataclasses.replace(e, known=still) for e, still in zip(entries, known)])


def check(jeer):
    agreeing, marks, total, failures = 0, 0, 0, []
    for profile in PROFILES:
        for path, (_, entries) in read_set(profile).items():
            answers = all_jeer_answers(jeer, profile, [entry.source for entry in entries])
            for entry, answer in zip(entries, answers):
                agrees = answer == entry.answer
                agreeing += agrees
                marks += entry.known and not agrees
                if agrees and entry.known:
                    failures.append("FAIL %s: jeer agrees now, so the mark ~ goes (the command unmark)\n%s" % (shown(path), written(entry)))
                elif not agrees and not entry.known:
                    failures.append("FAIL %s: jeer answers otherwise\n%sjeer:\n%s" % (shown(path), written(entry), written(Entry(entry.source, answer, False))))
                total += 1
    if not total:
        raise Misuse("no source in " + FIXTURES)
    print("rare forms: %d of %d agree, %d are known differences, %d failures" % (agreeing, total, marks, len(failures)))
    print("\n".join(failures))
    return not failures


def oracle():
    failures = 0
    for profile in PROFILES:
        placed = [(path, entry) for path, (_, entries) in read_set(profile).items() for entry in entries]
        answers = oracle_answers(profile, [entry.source for _, entry in placed])
        for (path, entry), answer in zip(placed, answers):
            if answer != entry.answer:
                failures += 1
                print("FAIL %s: this is not the oracle's answer, which is %s\n%s" % (shown(path), answer, written(entry)))
    return failures == 0


def git(*arguments):
    return subprocess.run(["git", *arguments], check=True, capture_output=True).stdout.decode()


def set_at(tree):
    """The files of the set in a tree of the repository git finds here, by the profile and the path."""
    names = git("ls-tree", "-r", "-z", "--name-only", "--full-tree", tree, "tests/fixtures").split("\0")
    found = [re.fullmatch(r"tests/fixtures/([^/]+)/rare-forms/.+\.txt", name) for name in names]
    return {(name[1], name[0]): git("cat-file", "blob", "%s:%s" % (tree, name[0])) for name in found if name}


def entries_at(files):
    """The entry of each source, by the profile and the source, with its path."""
    return {(profile, entry.source): (path, entry) for (profile, path), text in files.items() for entry in read_text(text, path)[1]}


def remarked(before, after):
    """Names the files that put a mark on a source the set held without one."""
    old, new = entries_at(set_at(before)), entries_at(set_at(after))
    paths = {path for key, (path, entry) in new.items() if entry.known and key in old and not old[key][1].known}
    for path in sorted(paths):
        print("- %s: a source that is in the set without a mark never gets one; only a new source comes with one" % path)


def beyond_unmarking(before, after):
    """Names the files that differ in more than deleted marks."""
    old, new = set_at(before), set_at(after)
    for key in sorted(old.keys() | new.keys()):
        kept, lines = ((files.get(key) or "").split("\n") for files in (old, new))
        if not only_unmarked(kept, lines):
            print("- %s: a commit that changes the set changes no production code (src/); only deleting marks goes with an implementation" % key[1])


def only_unmarked(old, new):
    """Whether the new lines are the old ones without some of the marks."""
    rest = iter(new + [None])
    wanted = next(rest)
    for line in old:
        if line == wanted:
            wanted = next(rest)
        elif line != "~":
            return False
    return wanted is None


def most_new(candidates, seen, most):
    """The candidates, pairs of a source and its forms, that bring most new forms for their length, one after the other."""
    seen, chosen = set(seen), []
    queue = [(-len(found - seen) / (len(source) + 40), source, found) for source, found in candidates]
    heapq.heapify(queue)
    while queue and len(chosen) < most:
        _, source, found = heapq.heappop(queue)
        worth = -len(found - seen) / (len(source) + 40)
        if worth and queue and worth > queue[0][0]:
            heapq.heappush(queue, (worth, source, found))
        elif worth:
            seen |= found
            chosen.append(source)
    return chosen


def untailed(answer):
    """The refusal without the sign that the message goes on, which google-java-format itself does not give."""
    match answer:
        case Text():
            return None
        case Refusal(place, message):
            return Refusal(place, message.removesuffix(" (...)"))


def choose(jeer, most, profile, sources, entries):
    """The sources, at most so many, that bring most forms the entries lack."""
    with tempfile.TemporaryDirectory() as directory:
        write_sources(directory, sources)
        placed = places(profile, directory)
    candidates = []
    for source, place, answer in zip(sources, placed, all_jeer_answers(jeer, profile, sources)):
        match place:
            case Endless():
                continue
            case Accepted():
                refusal = None
            case Refused(at, message):
                refusal = Refusal(at, message)
            case Crashed(_, message):
                refusal = Refusal(None, message)
        candidates.append((source, forms(profile, source, refusal, untailed(answer) != refusal)))
    seen = [forms(profile, entry.source, untailed(entry.answer), entry.known) for entry in entries]
    return most_new(candidates, set().union(*seen), most)


def every(profile, sources, entries):
    return sources


def add(jeer, topic, file, pick):
    profile, name = topic.split("/")
    if profile not in PROFILES:
        raise Misuse("no such profile: " + profile)
    text = read_source(file)
    sources = list(dict.fromkeys(source for source in text.split("\0" if "\0" in text else "\n") if source))
    files = read_set(profile)
    path = os.path.join(set_directory(profile), name + ".txt")
    head, old = files.get(path, ("# " + name, []))
    entries = [entry for _, held in files.values() for entry in held]
    held = {entry.source for entry in entries}
    sources = pick(profile, [source for source in sources if source not in held], entries)
    answers = oracle_answers(profile, sources)
    added = []
    for source, answer, jeers in zip(sources, answers, all_jeer_answers(jeer, profile, sources)):
        match answer:
            case Unanswered(reason):
                print("left out, for the oracle gives no answer (%s): %r" % (reason, source))
            case _:
                added.append(Entry(source, answer, jeers != answer))
    write_file(path, head, old + added)
    print("%s: %d sources added, %d of them known differences" % (shown(path), len(added), sum(entry.known for entry in added)))


def main(arguments):
    match arguments:
        case ["check", jeer]:
            return check(os.path.abspath(jeer))
        case ["unmark", jeer]:
            unmark(os.path.abspath(jeer))
            return check(os.path.abspath(jeer))
        case ["remarked", before, after]:
            remarked(before, after)
        case ["beyond-unmarking", before, after]:
            beyond_unmarking(before, after)
        case ["oracle"]:
            return oracle()
        case ["add", jeer, topic, file, "--all"]:
            add(os.path.abspath(jeer), topic, file, every)
        case ["add", jeer, topic, file, *most] if len(most) <= 1:
            pick = functools.partial(choose, os.path.abspath(jeer), int(most[0]) if most else 50)
            add(os.path.abspath(jeer), topic, file, pick)
        case _:
            raise Misuse(__doc__)
    return True


if __name__ == "__main__":
    sys.excepthook = misbehaved
    sys.exit(0 if main(sys.argv[1:]) else 1)
