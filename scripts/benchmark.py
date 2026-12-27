import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor

# On the idle development machine a run of 50 million instructions over a dev
# corpus file takes about 10 ms, startup included. A target in milliseconds is
# judged as a count of instructions, which load does not change.
INSTRUCTIONS_PER_MS = 5_000_000
# Counts of one binary differ by about 0.1 % at most between runs, and the sums of two profiled builds of one tree by less.
REGRESSION = 1.01
# n log n costs log(4n) / log(n) times as much per byte, at most 1.25 from n = 250 on.
NEAR_LINEAR = 1.25
RUNS = 100
PARALLEL = 64
PARALLEL_ROUNDS = 10
SPOTLESS_WARMUPS = 2
SPOTLESS_ROUNDS = 3
QUANTILES = (("p50", 0.5), ("p90", 0.9), ("p99", 0.99))
SIDES = ("base", "head")
ONE_PROCESSOR = ", one processor"

work, root = sys.argv[1:3]
corpus = os.path.join(root, "out/corpus/dev")
oracle = os.path.join(root, "out/oracle/gjf/dev")
valgrind = os.path.join(root, "scripts/valgrind.sh")
gradle = os.path.join(work, "gradle")
jeer, dynamic_jeer = ({side: os.path.join(work, "bin", side, name) for side in SIDES} for name in ("jeer", "jeer-dynamic"))
STDIN = ["--stdin", "--profile", "gjf"]
# The runs of the post-edit hook: format, then --check.
HOOK = ([], ["--check"])
# How valgrind counts a resource: its tool, the total it prints and the binaries it can count in.
COUNTERS = {
    "instructions": ("callgrind", rb"Collected : (\d+)", jeer),
    "bytes allocated": ("dhat", rb"Total: +([\d,]+) bytes", dynamic_jeer),
}
GRADLE = ["./gradlew", "--console=plain", "-Dorg.gradle.daemon.registry.base=" + os.path.join(work, "daemon"), "-Pprofile=gjf"]


def broken(message):
    print("benchmark: " + message, file=sys.stderr)
    sys.exit(2)


def misbehaved(kind, value, trace):
    sys.__excepthook__(kind, value, trace)
    os._exit(2)


sys.excepthook = misbehaved


def report(requirement, judged, limit, base, head):
    match judged:
        case "instructions":
            target = "< %d ms = %.1fM instructions" % (limit / INSTRUCTIONS_PER_MS, limit / 1e6)
            cells, holds = ("%.1fM" % (base / 1e6), "%.1fM" % (head / 1e6)), head < limit
        case "crowding":
            target = "<= %.2fx of one alone" % limit
            cells, holds = ("%.4fx" % base, "%.4fx" % head), head <= limit
        case "growth":
            target = "<= %.2fx" % limit
            cells, holds = ("%.2fx" % base, "%.2fx" % head), head <= limit
        case "processes":
            target = str(limit)
            cells, holds = (str(base), str(head)), head <= limit
        case "regression":
            target = "<= %.2fx of base" % limit
            cells, holds = ("%.1fM" % (base / 1e6), "%.1fM (%.4fx)" % (head / 1e6, head / base)), head <= limit * base
        case "speed":
            target = ">= %dx faster" % limit
            cells, holds = ("%.2fx" % base, "%.2fx" % head), head >= limit
        case _:
            broken("nothing judges " + judged)
    return (requirement, target, *cells, "pass" if holds else "FAIL")


def quantiles(values, key=None):
    ordered = sorted(values, key=key)
    return {name: ordered[math.ceil(q * len(ordered)) - 1] for name, q in QUANTILES}


def rotating(rounds, runs):
    order = list(runs)
    done = [
        (who, runs[who]())
        for index in range(rounds)
        for who in order[index % len(order) :] + order[: index % len(order)]
    ]
    return {who: [result for name, result in done if name == who] for who in order}


# Files of the corpus


def corpus_files(role):
    with open(os.path.join(work, role)) as names:
        return names.read().splitlines()


# Counts: what load does not change


def counted(resource, command, stdin="/dev/null"):
    tool, pattern, _ = COUNTERS[resource]
    with open(stdin, "rb") as source:
        ran = subprocess.run(
            [valgrind, "--tool=" + tool, "--%s-out-file=/dev/null" % tool] + command,
            stdin=source, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, cwd=root,
        )
    found = re.search(pattern, ran.stderr)
    if ran.returncode not in (0, 1) or not found:
        broken("%s: %s: %s" % (tool, command, ran.stderr.decode(errors="replace")[-500:]))
    return int(found.group(1).replace(b",", b""))


# The peak a child reports is never below that of the process that starts it, so
# a small process starts jeer.
STARTER = """
import os, sys
pid = os.posix_spawn(sys.argv[1], sys.argv[1:], os.environ)
_, status, usage = os.wait4(pid, 0)
print(usage.ru_maxrss * 1024, file=sys.stderr)
sys.exit(os.waitstatus_to_exitcode(status))
"""


def peak_memory(command, stdin, stdout):
    with open(stdin, "rb") as source, open(stdout, "wb") as output:
        ran = subprocess.run([sys.executable, "-I", "-S", "-c", STARTER] + command, stdin=source, stdout=output, stderr=subprocess.PIPE)
    if ran.returncode not in (0, 1):
        broken("%s: %s" % (command, ran.stderr.decode(errors="replace")[-500:]))
    return int(ran.stderr)


# What jeer allocates for an empty input it allocates once in every process: a
# file costs the bytes beyond that.
def beyond_empty(counts):
    empty = {side: counted("bytes allocated", [dynamic_jeer[side]] + STDIN) for side in SIDES}
    beyond = {side: {source: total - empty[side] for source, total in counts[side].items()} for side in SIDES}
    for side in SIDES:
        for source, count in (("an empty input", empty[side]), *beyond[side].items()):
            if count <= 0:
                broken("dhat: %s allocates %d bytes for %s" % (dynamic_jeer[side], count, source))
    return beyond


def hook_instructions(binary, source):
    path = shutil.copy(source, tempfile.mkdtemp(dir=work))
    return sum(counted("instructions", [binary, "--profile", "gjf", *mode, path]) for mode in HOOK)


# Wall time: reported, never judged


def finished(command, stdin="/dev/null"):
    actions = [
        (os.POSIX_SPAWN_OPEN, 0, stdin, os.O_RDONLY, 0),
        (os.POSIX_SPAWN_OPEN, 1, "/dev/null", os.O_WRONLY, 0),
    ]
    start = time.perf_counter()
    pid = os.posix_spawn(command[0], command, os.environ, file_actions=actions)
    _, status, usage = os.wait4(pid, 0)
    elapsed = time.perf_counter() - start
    if os.waitstatus_to_exitcode(status) not in (0, 1):
        broken("%s exits with %d" % (command, os.waitstatus_to_exitcode(status)))
    return elapsed, usage.ru_utime + usage.ru_stime


def hooks_at_once(binary, source, parallel):
    paths = [shutil.copy(source, tempfile.mkdtemp(dir=work)) for _ in range(parallel)]
    gate = threading.Barrier(parallel)

    def hook(path):
        gate.wait()
        return sum(finished([binary, "--profile", "gjf", *mode, path])[0] for mode in HOOK)

    with ThreadPoolExecutor(parallel) as pool:
        return list(pool.map(hook, paths))


def show(title, rounds, run):
    before = os.getloadavg()[0]
    results = rotating(rounds, {side: lambda side=side: run(jeer[side]) for side in SIDES})
    after = os.getloadavg()[0]
    for side, runs in results.items():
        times = [elapsed for run_times in runs for elapsed in run_times]
        distribution = " ".join("%s %.2f" % (name, elapsed * 1000) for name, elapsed in quantiles(times).items())
        print("  %-34s %s ms  %-28s (%d runs, load average %.2f to load average %.2f)" % (title, side, distribution, len(times), before, after))


# Inputs that grow


SHAPES = {
    "deep nesting: parentheses": (1000, lambda n: "class A { int x = " + "(" * n + "1" + ")" * n + "; }"),
    "deep nesting: calls": (250, lambda n: "class A { int x = " + "f(" * n + "1" + ")" * n + "; }"),
    "deep nesting: blocks": (250, lambda n: "class A { void f() " + "{ if (a) " * n + "{}" + " }" * n + " }"),
    "deep nesting: classes": (250, lambda n: "class A { " + "class B { " * n + "}" * n + " }"),
    "deep nesting: lambdas": (250, lambda n: "class A { R r = " + "x -> " * n + "1; }"),
    "long method chain": (1000, lambda n: "class A { void f() { a" + ".b(c)" * n + "; } }"),
    "long operator chain": (2000, lambda n: "class A { int x = 1" + " + 1" * n + "; }"),
    "huge file: methods": (
        2000,
        lambda n: "class A {\n" + "\n".join(
            "  /** Returns {@code a} plus %d. */\n  int f%d(int a) {\n    // adds\n    return a + %d;\n  }\n" % (i, i, i)
            for i in range(n)
        ) + "}\n",
    ),
    "long line comment": (5000, lambda n: "class A {\n  // " + "word " * n + "\n}\n"),
    "long condition": (2000, lambda n: "class A { boolean x = " + " || ".join(["a && b"] * n) + "; }"),
    "long else-if chain": (1000, lambda n: "class A { void f() { " + "if (a) {} else " * n + "{} } }"),
    "long sum of names": (1000, lambda n: "class A { String x = " + " + ".join("someLongName%d" % i for i in range(n)) + "; }"),
    "long instanceof chain": (1000, lambda n: "class A { boolean x = " + " && ".join(["a instanceof B"] * n) + "; }"),
    "many static imports": (
        2000,
        lambda n: "".join("import static a.B.c%d;\n" % i for i in range(n))
        + "\nclass A { int x = " + " + ".join("c%d" % i for i in range(n)) + "; }\n",
    ),
    "many cleanups": (
        50,
        lambda n: "class A {\n" + "  static public int a;; @B() int b; F c = (d) -> d; void e() { ; } // f\n" * n + "}\n",
    ),
}


def grown():
    inputs = {
        (shape, size): os.path.join(work, "%s-%d.java" % (shape, size))
        for shape, (small, _) in SHAPES.items()
        for size in (small, 4 * small)
    }
    for (shape, size), path in inputs.items():
        with open(path, "w") as file:
            file.write(SHAPES[shape][1](size))
    return inputs


# Whole corpus against Spotless


def daemon_cpu():
    logs = [name for _, _, names in os.walk(os.path.join(work, "daemon")) for name in names if name.endswith(".out.log")]
    if len(logs) != 1:
        broken("expected one Gradle daemon, found %s" % logs)
    with open("/proc/%s/stat" % re.fullmatch(r"daemon-(\d+)\.out\.log", logs[0]).group(1)) as stat:
        fields = stat.read().rsplit(")", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")


def over_corpus(run):
    for left in ("build", "work"):
        shutil.rmtree(os.path.join(gradle, left), ignore_errors=True)
    shutil.copytree(os.path.join(work, "pristine"), os.path.join(gradle, "work"))
    return run()


def giving_oracle_output(who, run):
    result = over_corpus(run)
    if subprocess.run(["diff", "-rq", os.path.join(work, "expected"), os.path.join(gradle, "work")], stdout=subprocess.DEVNULL).returncode != 0:
        broken("%s did not give the oracle's output for the whole corpus" % who)
    return result


def spotless_apply():
    start = time.perf_counter()
    with open(os.path.join(work, "gradle.log"), "w+b") as log:
        client = subprocess.Popen(
            GRADLE + ["--rerun-tasks", "--no-build-cache", "spotlessApply"],
            cwd=gradle, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
        )
        _, status, usage = os.wait4(client.pid, 0)
        wall = time.perf_counter() - start
        client.returncode = os.waitstatus_to_exitcode(status)
        log.seek(0)
        text = log.read().decode(errors="replace")
    if client.returncode != 0 or "2 actionable tasks: 2 executed" not in text:
        broken("Spotless did not run every task: " + text[-1000:])
    return wall, usage.ru_utime + usage.ru_stime


def spotless_with_daemon():
    before = daemon_cpu()
    wall, client_cpu = spotless_apply()
    return wall, client_cpu + daemon_cpu() - before


def whole_corpus(files):
    for target, tree in (("pristine", corpus), ("expected", oracle)):
        os.mkdir(os.path.join(work, target))
        for index, name in enumerate(files):
            shutil.copyfile(os.path.join(tree, name), os.path.join(work, target, "F%05d.java" % index))
    # Threads that share a core take more CPU time for the same work, so the row
    # judges jeer on one processor, where it formats on one thread.
    pinned = [shutil.which("taskset"), "-c", str(min(os.sched_getaffinity(0)))]
    apply = {
        side + where: lambda command=[*prefix, jeer[side], "--profile", "gjf", os.path.join(gradle, "work")]: finished(command)
        for where, prefix in (("", []), (ONE_PROCESSOR, pinned))
        for side in SIDES
    }
    # The base may differ from the oracle where the current tree fixes it.
    runs = {
        "spotless": lambda: giving_oracle_output("Spotless", spotless_with_daemon),
        **{
            who: lambda who=who: giving_oracle_output("jeer", apply[who]) if who.startswith("head") else over_corpus(apply[who])
            for who in apply
        },
    }
    try:
        warmups = [giving_oracle_output("Spotless", spotless_apply)[0] for _ in range(SPOTLESS_WARMUPS)]
        before = os.getloadavg()[0]
        measured = rotating(SPOTLESS_ROUNDS, runs)
        after = os.getloadavg()[0]
    finally:
        subprocess.run(GRADLE + ["--stop"], cwd=gradle, stdout=subprocess.DEVNULL, check=True)
    print("whole dev corpus, %d files, alternating runs (load average %.2f to load average %.2f)" % (len(files), before, after))
    print("  Spotless warm-up runs, not counted: " + ", ".join("%.1f s" % wall for wall in warmups))
    for who, results in measured.items():
        print("  %-20s wall %s s, CPU %s s" % (
            who, ", ".join("%.1f" % wall for wall, _ in results), ", ".join("%.1f" % cpu for _, cpu in results)))
    least = {who: min(cpu for _, cpu in results) for who, results in measured.items()}
    return report(
        "whole dev corpus against warm Spotless, least CPU time, jeer on one processor", "speed", 10,
        *(least["spotless"] / least[side + ONE_PROCESSOR] for side in SIDES),
    )


files = corpus_files("accepted")
sample = [os.path.join(corpus, name) for name in corpus_files("measured")]
inputs = grown()
print("%d of the %d dev corpus files, evenly spread by size; load average %.2f" % (len(sample), len(files), os.getloadavg()[0]))

with ThreadPoolExecutor(os.cpu_count()) as pool:
    def each(count, binaries, sources):
        return {side: dict(zip(sources, pool.map(lambda source: count(binaries[side], source), sources))) for side in SIDES}

    hook_counts = each(hook_instructions, jeer, sample)
    cold_counts, cold_bytes, shape_counts, shape_bytes = (
        each(lambda binary, source: counted(resource, [binary] + STDIN, source), binaries, sources)
        for sources in (sample, list(inputs.values()))
        for resource, (_, _, binaries) in COUNTERS.items()
    )

cold_bytes, shape_bytes = beyond_empty(cold_bytes), beyond_empty(shape_bytes)
at = quantiles(sample, key=cold_counts["head"].get)
with ThreadPoolExecutor(PARALLEL) as pool:
    crowded = {side: list(pool.map(lambda _: hook_instructions(jeer[side], at["p50"]), range(PARALLEL))) for side in SIDES}


def growth(shape, side):
    sources = [inputs[shape, size] for size in (SHAPES[shape][0], 4 * SHAPES[shape][0])]
    outputs = [source + ".out" for source in sources]
    peaks = [peak_memory([jeer[side]] + STDIN, source, output) for source, output in zip(sources, outputs)]
    little, large = (os.path.getsize(source) + os.path.getsize(output) for source, output in zip(sources, outputs))
    return {
        resource: (more / large) / (less / little)
        for resource, (less, more) in (("instructions", [shape_counts[side][source] for source in sources]), ("peak memory", peaks))
    }


def started(side):
    trace = os.path.join(work, "trace")
    path = shutil.copy(at["p50"], tempfile.mkdtemp(dir=work))
    finished([shutil.which("strace"), "-f", "-qq", "-o", trace, "-e", "trace=fork,vfork,clone,clone3", jeer[side], "--profile", "gjf", path])
    with open(trace) as lines:
        return sum(1 for line in lines if re.search(r"\b(v?fork|clone3?)\(", line) and "CLONE_THREAD" not in line)


growths = {shape: {side: growth(shape, side) for side in SIDES} for shape in SHAPES}
counted_rows = [
    *(
        report("%s, %s of the files" % (title, name), "instructions", budget * INSTRUCTIONS_PER_MS, *(quantiles(counts[side].values())[name] for side in SIDES))
        for title, counts, budget in (("cold single file", cold_counts, 10), ("post-edit hook", hook_counts, 20))
        for name, _ in QUANTILES
    ),
    report(
        "post-edit hook, %d at once, p99 instructions" % PARALLEL, "crowding", REGRESSION,
        *(quantiles(crowded[side])["p99"] / hook_counts[side][at["p50"]] for side in SIDES),
    ),
    *(
        report("%s, %s per byte at 4x n" % (shape, resource), "growth", NEAR_LINEAR, *(by_side[side][resource] for side in SIDES))
        for shape, by_side in growths.items()
        for resource in ("instructions", "peak memory")
    ),
    report("no resident process, processes jeer starts", "processes", 0, *(started(side) for side in SIDES)),
    *(
        report("no regression: " + title, "regression", REGRESSION, *(sum(counts[side].values()) for side in SIDES))
        for title, counts in (
            ("instructions, cold sample", cold_counts), ("instructions, hook sample", hook_counts), ("instructions, growing inputs", shape_counts),
            ("bytes allocated beyond an empty input, cold sample", cold_bytes),
            ("bytes allocated beyond an empty input, growing inputs", shape_bytes),
        )
    ),
]

# The load of the counting has passed when the wall time is measured.
rows = counted_rows + [whole_corpus(files)]

print("wall time of alternating runs, not judged")
for name, source in at.items():
    label = "%s file, %d B" % (name, os.path.getsize(source))
    show("cold, " + label, RUNS, lambda binary: [finished([binary] + STDIN, source)[0]])
    show("hook, " + label, RUNS, lambda binary: hooks_at_once(binary, source, 1))
show("hook, p50 file, %d at once" % PARALLEL, PARALLEL_ROUNDS, lambda binary: hooks_at_once(binary, at["p50"], PARALLEL))
print("  (%d hooks at once share %d processors, so most of them wait for one)" % (PARALLEL, os.cpu_count()))

print("requirements")
table = [("requirement", "target", "merge-base", "current tree", "verdict")] + rows
widths = [max(len(row[column]) for row in table) for column in range(5)]
for row in table:
    print("  " + "  ".join(cell.ljust(width) for cell, width in zip(row, widths)))
sys.exit(1 if any(row[4] == "FAIL" for row in rows) else 0)
