"""Regression set of short sources in rare forms, in tests/fixtures/<profile>/rare-forms/<topic>.txt.

usage (python3 -I scripts/rare-forms.py ...):
  check <jeer> [--unmark]                       jeer's answers against the set; --unmark deletes the marks that went stale
  oracle                                        the set's answers against the oracle
  add <jeer> <profile>/<topic> <file> [<n>]     adds the n (50) sources of a file that bring most forms the set lacks, with
                                                the oracle's answers; the file has one a line, or separated by NUL
  add <jeer> <profile>/<topic> <file> --all     adds every source of the file

A file starts with a "#" line; a blank line ends each entry. The marks at the start of a line:
  <  a line of the source
  >  a line of the formatted text, which ends in a line end unless ">\\" follows
  =  the oracle leaves the source as it is
  !  the refusal: line:column: message, or the message alone where the oracle gives no place
  ~  a known difference: jeer answers otherwise today
A blank and the text follow the mark, or a JSON string where the text holds what a reader would not see.
"""

import collections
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

Entry = collections.namedtuple("Entry", "source answer known")
Text = collections.namedtuple("Text", "text")
Refusal = collections.namedtuple("Refusal", "place message")


class Misuse(Exception):
    pass


def misbehaved(kind, value, trace):
    sys.stderr.write("rare-forms: %s: %s\n" % (kind.__name__, value))
    sys.exit(2)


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
        case Refusal(place, message):
            lines.append(marked("!", "%s: %s" % (place, message) if place else message))
        case Text(text) if text == entry.source:
            lines.append("=")
        case Text(text):
            ended = text.endswith("\n")
            lines += [marked(">", line) for line in (text[:-1] if ended else text).split("\n")]
            lines += [] if ended else [">\\"]
    return "\n".join(lines) + "\n"


def read_entry(block, name):
    lines = collections.defaultdict(list)
    for line in block.split("\n"):
        lines[line[0]].append(line[1:])
    source = "\n".join(unmarked(rest) for rest in lines["<"])
    if not lines["<"] or set(lines) - set("<>=!~") or sum(mark in lines for mark in ">=!") != 1:
        raise Misuse("%s: no entry: %s" % (name, block))
    if "!" in lines:
        refusal = re.fullmatch(r"(?:(\d+:\d+): )?(.*)", unmarked(lines["!"][0]), re.S)
        answer = Refusal(refusal[1], refusal[2])
    elif "=" in lines:
        answer = Text(source)
    else:
        unended = lines[">"][-1] == "\\"
        shown = lines[">"][:-1] if unended else lines[">"]
        answer = Text("\n".join(unmarked(rest) for rest in shown) + ("" if unended else "\n"))
    return Entry(source, answer, "~" in lines)


def read_file(path):
    with open(path, encoding="utf-8", newline="") as file:
        blocks = [block for block in file.read().strip("\n").split("\n\n") if block]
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
    return {os.path.join(directory, name): read_file(os.path.join(directory, name)) for name in names}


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
            int(found[1]): Refusal(found[2], found[3])
            for found in re.finditer(r"^jeer: \./(\d+)\.java:(?:(\d+:\d+): )?(.*)$", ran.stderr.decode(), re.M)
        }
        return [
            refusals.get(index) or Text(read_source(os.path.join(directory, "%d.java" % index)))
            for index in range(len(sources))
        ]


def all_jeer_answers(jeer, profile, sources):
    chunks = [sources[start : start + CHUNK] for start in range(0, len(sources), CHUNK)]
    return [answer for chunk in chunks for answer in jeer_answers(jeer, profile, chunk)]


def jar(name):
    caches = os.path.join(os.environ.get("GRADLE_USER_HOME", os.path.expanduser("~/.gradle")), "caches")
    found = sorted(
        os.path.join(directory, file)
        for directory, _, files in os.walk(caches)
        for file in files
        if re.fullmatch(name, file)
    )
    if not found:
        raise Misuse("no %s: run scripts/oracle.sh once so Gradle fetches it" % name)
    return found[-1]


def places(profile, directory):
    """The place and the message of each refusal, which Spotless gives without the column."""
    names = ("google-java-format-2.0.0", r"guava-[\d.]+-jre", r"commonmark-[\d.]+", r"commonmark-ext-gfm-tables-[\d.]+")
    jars = [jar(name + r"\.jar") for name in names]
    packages = ("api", "code", "comp", "file", "main", "parser", "tree", "util")
    exports = ["--add-exports=jdk.compiler/com.sun.tools.javac.%s=ALL-UNNAMED" % package for package in packages]
    tool = os.path.join(ROOT, "tools", "refusal-places", "RefusalPlaces.java")
    # A JVM that throws the same exception often leaves its message out without this flag, as Spotless's does at times.
    flags = ["-XX:-OmitStackTraceInFastThrow", *exports]
    ran = subprocess.run(["java", *flags, "-cp", ":".join(jars), tool, profile, directory], capture_output=True, timeout=600)
    if ran.returncode != 0:
        raise Misuse("the places of the refusals: " + ran.stderr.decode()[-2000:])
    return [line.split("\t", 2) for line in ran.stdout.decode().split("\n")[:-1]]


def spotless_answers(profile, directory, count):
    """The answers of scripts/oracle.sh: a text, or the line and the message of the refusal."""
    with tempfile.TemporaryDirectory() as out:
        subprocess.run([os.path.join(ROOT, "scripts", "oracle.sh"), profile, directory, out], check=True, timeout=600)
        answers = []
        for index in range(count):
            path = os.path.join(out, "%d.java" % index)
            if os.path.exists(path):
                answers.append(Text(read_source(path)))
                continue
            error = re.match(r"(?:L(\d+)|LINE_UNDEFINED) [\w-]+\([^)]*\) (?:error: )?(.*)", read_source(path + ".error"))
            answers.append(Refusal(error[1], error[2]))
        return answers


def oracle_answers(profile, sources):
    """The oracle's answer to each source, or the reason it has none."""
    if not sources:
        return []
    with tempfile.TemporaryDirectory() as whole, tempfile.TemporaryDirectory() as ending:
        write_sources(whole, sources)
        placed = places(profile, whole)
        ends = [index for index, (place, _, _) in enumerate(placed) if place != "endless"]
        write_sources(ending, [sources[index] for index in ends])
        answers = ["javac does not end on it"] * len(sources)
        for index, answer in zip(ends, spotless_answers(profile, ending, len(ends))):
            place, crash, message = placed[index]
            line = place.split(":")[0]
            match answer:
                case Text():
                    answers[index] = answer
                case Refusal(at, told) if line == (at or "nowhere") and told.removesuffix(" (...)") == message:
                    answers[index] = Refusal(place if at else None, told)
                case Refusal(None, told) if crash and told == crash + " (...)":
                    answers[index] = Refusal(None, message + " (...)")
                case _:
                    answers[index] = "Spotless says %s, google-java-format %s %s" % (answer, place, message)
        return answers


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
    line, column = map(int, (refusal and refusal.place or "0:0").split(":"))
    end = sum(len(text) + 1 for text in source.split("\n")[: line - 1]) + column - 1 if line else len(source)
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


def check(jeer, unmark):
    agreeing, marks, total, failures = 0, 0, 0, []
    for profile in PROFILES:
        for path, (head, entries) in read_set(profile).items():
            answers = all_jeer_answers(jeer, profile, [entry.source for entry in entries])
            if unmark:
                entries = [e._replace(known=e.known and answer != e.answer) for e, answer in zip(entries, answers)]
                write_file(path, head, entries)
            for entry, answer in zip(entries, answers):
                agrees = answer == entry.answer
                agreeing += agrees
                marks += entry.known and not agrees
                if agrees and entry.known:
                    failures.append("FAIL %s: jeer agrees now, so the mark ~ goes (check --unmark)\n%s" % (shown(path), written(entry)))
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


def refusal_of(place, message):
    return None if place == "accepted" else Refusal(None if place == "nowhere" else place, message)


def choose(jeer, profile, sources, entries, most):
    with tempfile.TemporaryDirectory() as directory:
        write_sources(directory, sources)
        placed = places(profile, directory)
    candidates = []
    for source, (place, _, message), answer in zip(sources, placed, all_jeer_answers(jeer, profile, sources)):
        refusal = refusal_of(place, message)
        told = answer._replace(message=answer.message.removesuffix(" (...)")) if isinstance(answer, Refusal) else None
        if place != "endless":
            candidates.append((source, forms(profile, source, refusal, told != refusal)))
    refusals = [entry.answer if isinstance(entry.answer, Refusal) else None for entry in entries]
    seen = [forms(profile, entry.source, refusal, entry.known) for entry, refusal in zip(entries, refusals)]
    return most_new(candidates, set().union(*seen), most)


def add(jeer, topic, file, most):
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
    sources = [source for source in sources if source not in held]
    if most is not None:
        sources = choose(jeer, profile, sources, entries, most)
    answers = oracle_answers(profile, sources)
    added = []
    for source, answer, jeers in zip(sources, answers, all_jeer_answers(jeer, profile, sources)):
        if isinstance(answer, str):
            print("left out, for the oracle gives no answer (%s): %r" % (answer, source))
        else:
            added.append(Entry(source, answer, jeers != answer))
    write_file(path, head, old + added)
    print("%s: %d sources added, %d of them known differences" % (shown(path), len(added), sum(entry.known for entry in added)))


def main(arguments):
    match arguments:
        case ["check", jeer]:
            return check(os.path.abspath(jeer), False)
        case ["check", jeer, "--unmark"]:
            return check(os.path.abspath(jeer), True)
        case ["oracle"]:
            return oracle()
        case ["add", jeer, topic, file, "--all"]:
            add(os.path.abspath(jeer), topic, file, None)
        case ["add", jeer, topic, file, *most] if len(most) <= 1:
            add(os.path.abspath(jeer), topic, file, int(most[0]) if most else 50)
        case _:
            raise Misuse(__doc__)
    return True


if __name__ == "__main__":
    sys.excepthook = misbehaved
    sys.exit(0 if main(sys.argv[1:]) else 1)
