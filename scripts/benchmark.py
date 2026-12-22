import itertools
import math
import os
import re
import shutil
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor

# On the idle development machine a run of 50 million instructions over a dev
# corpus file takes about 10 ms, startup included. A target in milliseconds is
# judged as a count of instructions, which load does not change.
INSTRUCTIONS_PER_MS = 5_000_000
# Counts of one binary differ by less than 0.01 % between runs.
REGRESSION = 1.01
# n log n costs log(4n) / log(n) times as much per byte, at most 1.25 from n = 250 on.
NEAR_LINEAR = 1.25
SAMPLE_EVERY = 50
RUNS = 100
PARALLEL = 64
PARALLEL_ROUNDS = 10
SPOTLESS_WARMUPS = 2
SPOTLESS_ROUNDS = 3
QUANTILES = (("p50", 0.5), ("p90", 0.9), ("p99", 0.99))
SIDES = ("base", "head")

work, root = sys.argv[1:3]
corpus = os.path.join(root, "out/corpus/dev")
oracle = os.path.join(root, "out/oracle/gjf/dev")
valgrind = os.path.join(root, "scripts/valgrind.sh")
jeer = {side: os.path.join(work, "bin", side, "jeer") for side in SIDES}
STDIN = ["--stdin", "--profile", "gjf"]
fresh = map(str, itertools.count())
rows = []


def broken(message):
    print("benchmark: " + message, file=sys.stderr)
    sys.exit(2)


def misbehaved(kind, value, trace):
    sys.__excepthook__(kind, value, trace)
    os._exit(2)


sys.excepthook = misbehaved


def report(requirement, target, base, head, holds):
    rows.append((requirement, target, base, head, "pass" if holds else "FAIL"))


def quantile(values, q, key=None):
    return sorted(values, key=key)[math.ceil(q * len(values)) - 1]


def millions(count):
    return "%.1fM" % (count / 1e6)


def distribution(times):
    return " ".join("%s %.2f" % (name, quantile(times, q) * 1000) for name, q in QUANTILES)


def load():
    return "load average %.2f" % os.getloadavg()[0]


def scratch(source):
    path = os.path.join(work, "scratch", next(fresh), "A.java")
    os.makedirs(os.path.dirname(path))
    shutil.copyfile(source, path)
    return path


# Files of the corpus


def corpus_files():
    names = [
        os.path.relpath(os.path.join(directory, name), corpus)
        for directory, _, names in os.walk(corpus)
        for name in names
        if name.endswith(".java")
    ]
    accepted = [name for name in names if os.path.exists(os.path.join(oracle, name))]
    return sorted(accepted, key=lambda name: (os.path.getsize(os.path.join(corpus, name)), name))


# Counts: what load does not change


def counted(tool, pattern, command, stdin):
    with open(stdin, "rb") as source:
        ran = subprocess.run(
            [valgrind, "--tool=" + tool, "--%s-out-file=/dev/null" % tool] + command,
            stdin=source, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, cwd=root,
        )
    found = re.search(pattern, ran.stderr)
    if ran.returncode not in (0, 1) or not found:
        broken("%s: %s: %s" % (tool, command, ran.stderr.decode(errors="replace")[-500:]))
    return int(found.group(1).replace(b",", b""))


def instructions(command, stdin="/dev/null"):
    return counted("callgrind", rb"Collected : (\d+)", command, stdin)


def allocated(command, stdin):
    return counted("dhat", rb"Total: +([\d,]+) bytes", command, stdin)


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


def hook_instructions(binary, source):
    path = scratch(source)
    format_run = instructions([binary, "--profile", "gjf", path])
    return format_run + instructions([binary, "--profile", "gjf", "--check", path])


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
    return elapsed, usage


def cold(binary, source):
    return finished([binary] + STDIN, stdin=source)[0]


def hook(binary, path):
    formatted, _ = finished([binary, "--profile", "gjf", path])
    checked, _ = finished([binary, "--profile", "gjf", "--check", path])
    return formatted + checked


def alternating(count, run):
    times = {side: [] for side in SIDES}
    for index in range(count):
        for side in SIDES[:: 1 if index % 2 else -1]:
            times[side] += run(jeer[side])
    return times


def at_once(binary, source):
    paths = [scratch(source) for _ in range(PARALLEL)]
    gate = threading.Barrier(PARALLEL)

    def one(path):
        gate.wait()
        return hook(binary, path)

    with ThreadPoolExecutor(PARALLEL) as pool:
        return list(pool.map(one, paths))


def show(title, times, before):
    for side in SIDES:
        print("  %-34s %s ms  %-28s (%d runs, %s to %s)" % (title, side, distribution(times[side]), len(times[side]), before, load()))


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
}


def grown():
    inputs = {}
    for shape, (small, text) in SHAPES.items():
        for size in (small, 4 * small):
            path = os.path.join(work, "shape-%s.java" % next(fresh))
            with open(path, "w") as file:
                file.write(text(size))
            inputs[shape, size] = path
    return inputs


# Whole corpus against Spotless


def spotless_command(*arguments):
    registry = "-Dorg.gradle.daemon.registry.base=" + os.path.join(work, "daemon")
    return ["./gradlew", "--console=plain", registry, "-Pprofile=gjf", *arguments]


def daemon_pid():
    logs = [name for _, _, names in os.walk(os.path.join(work, "daemon")) for name in names if name.endswith(".out.log")]
    if len(logs) != 1:
        broken("expected one Gradle daemon, found %s" % logs)
    return int(re.fullmatch(r"daemon-(\d+)\.out\.log", logs[0]).group(1))


def cpu_of(pid):
    with open("/proc/%d/stat" % pid) as stat:
        fields = stat.read().rsplit(")", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")


def used(usage):
    return usage.ru_utime + usage.ru_stime


def restored(gradle):
    shutil.rmtree(os.path.join(gradle, "build"), ignore_errors=True)
    shutil.rmtree(os.path.join(gradle, "work"), ignore_errors=True)
    shutil.copytree(os.path.join(work, "pristine"), os.path.join(gradle, "work"))


def matches_oracle(gradle, who):
    expected, actual = os.path.join(work, "expected"), os.path.join(gradle, "work")
    if subprocess.run(["diff", "-rq", expected, actual], stdout=subprocess.DEVNULL).returncode != 0:
        broken("%s did not give the oracle's output for the whole corpus" % who)


def spotless_run(gradle, warm):
    restored(gradle)
    before = cpu_of(daemon_pid()) if warm else 0.0
    start = time.perf_counter()
    with open(os.path.join(work, "gradle.log"), "w+b") as log:
        client = subprocess.Popen(
            spotless_command("--rerun-tasks", "--no-build-cache", "spotlessApply"),
            cwd=gradle, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
        )
        _, status, usage = os.wait4(client.pid, 0)
        client.returncode = os.waitstatus_to_exitcode(status)
        elapsed = time.perf_counter() - start
        log.seek(0)
        text = log.read().decode(errors="replace")
    if client.returncode != 0 or "2 actionable tasks: 2 executed" not in text:
        broken("Spotless did not run every task: " + text[-1000:])
    cpu = cpu_of(daemon_pid()) - before + used(usage)
    matches_oracle(gradle, "Spotless")
    return elapsed, cpu


def jeer_run(gradle, side):
    restored(gradle)
    elapsed, usage = finished([jeer[side], "--profile", "gjf", os.path.join(gradle, "work")])
    if side == "head":
        matches_oracle(gradle, "jeer")
    return elapsed, used(usage)


def whole_corpus(files):
    gradle = os.path.join(work, "gradle")
    for target, tree in (("pristine", corpus), ("expected", oracle)):
        os.mkdir(os.path.join(work, target))
        for index, name in enumerate(files):
            shutil.copyfile(os.path.join(tree, name), os.path.join(work, target, "F%05d.java" % index))
    runs = {"spotless": lambda: spotless_run(gradle, True)}
    runs.update({side: lambda side=side: jeer_run(gradle, side) for side in SIDES})
    measured = {who: [] for who in runs}
    try:
        warmups = [spotless_run(gradle, index > 0)[0] for index in range(SPOTLESS_WARMUPS)]
        before = load()
        order = list(runs)
        for index in range(SPOTLESS_ROUNDS):
            for who in order[index % 3 :] + order[: index % 3]:
                measured[who].append(runs[who]())
    finally:
        subprocess.run(spotless_command("--stop"), cwd=gradle, stdout=subprocess.DEVNULL, check=True)
    print("whole dev corpus, %d files, alternating runs (%s to %s)" % (len(files), before, load()))
    print("  Spotless warm-up runs, not counted: " + ", ".join("%.1f s" % wall for wall in warmups))
    for who, results in measured.items():
        print("  %-9s wall %s s, CPU %s s" % (
            who, ", ".join("%.1f" % wall for wall, _ in results), ", ".join("%.1f" % cpu for _, cpu in results)))
    least = {who: min(cpu for _, cpu in results) for who, results in measured.items()}
    ratio = {side: least["spotless"] / least[side] for side in SIDES}
    report(
        "whole dev corpus against warm Spotless, least CPU time", ">= 10x faster",
        "%.2fx" % ratio["base"], "%.2fx" % ratio["head"], ratio["head"] >= 10,
    )


files = corpus_files()
sample = [os.path.join(corpus, name) for name in files[SAMPLE_EVERY - 1 :: SAMPLE_EVERY]]
inputs = grown()
print("%d of the %d dev corpus files, every %dth by size; %s" % (len(sample), len(files), SAMPLE_EVERY, load()))

with ThreadPoolExecutor(os.cpu_count()) as pool:
    def each(count, sources):
        return {side: dict(zip(sources, pool.map(lambda source: count(jeer[side], source), sources))) for side in SIDES}

    cold_counts = each(lambda binary, source: instructions([binary] + STDIN, source), sample)
    hook_counts = each(hook_instructions, sample)
    cold_bytes = each(lambda binary, source: allocated([binary] + STDIN, source), sample)
    shape_counts = each(lambda binary, source: instructions([binary] + STDIN, source), list(inputs.values()))
    shape_bytes = each(lambda binary, source: allocated([binary] + STDIN, source), list(inputs.values()))

at = {name: quantile(sample, q, key=cold_counts["head"].get) for name, q in QUANTILES}
with ThreadPoolExecutor(PARALLEL) as pool:
    crowded = {side: list(pool.map(lambda _: hook_instructions(jeer[side], at["p50"]), range(PARALLEL))) for side in SIDES}

for title, counts, budget in (("cold single file", cold_counts, 10), ("post-edit hook", hook_counts, 20)):
    for name, q in QUANTILES:
        base, head = (quantile(counts[side].values(), q) for side in SIDES)
        limit = budget * INSTRUCTIONS_PER_MS
        report("%s, %s of the files" % (title, name), "< %d ms = %s instructions" % (budget, millions(limit)), millions(base), millions(head), head < limit)

crowding = {side: quantile(crowded[side], 0.99) / hook_counts[side][at["p50"]] for side in SIDES}
report("post-edit hook, %d at once, p99 instructions" % PARALLEL, "<= %.2fx of one alone" % REGRESSION, "%.4fx" % crowding["base"], "%.4fx" % crowding["head"], crowding["head"] <= REGRESSION)

for shape, (small, _) in SHAPES.items():
    growth = {}
    for side in SIDES:
        measured = []
        for size in (small, 4 * small):
            source, output = inputs[shape, size], os.path.join(work, "output")
            peak = peak_memory([jeer[side]] + STDIN, source, output)
            bytes_handled = os.path.getsize(source) + os.path.getsize(output)
            measured.append((shape_counts[side][source] / bytes_handled, peak / bytes_handled))
        growth[side] = [large / little for little, large in zip(*measured)]
    for index, resource in enumerate(("instructions", "peak memory")):
        report("%s, %s per byte at 4x n" % (shape, resource), "<= %.2fx" % NEAR_LINEAR, "%.2fx" % growth["base"][index], "%.2fx" % growth["head"][index], growth["head"][index] <= NEAR_LINEAR)

started = {}
for side in SIDES:
    trace = os.path.join(work, "trace")
    finished([shutil.which("strace"), "-f", "-qq", "-o", trace, "-e", "trace=fork,vfork,clone,clone3", jeer[side], "--profile", "gjf", scratch(at["p50"])])
    with open(trace) as lines:
        started[side] = sum(1 for line in lines if re.search(r"\b(v?fork|clone3?)\(", line) and "CLONE_THREAD" not in line)
report("no resident process, processes jeer starts", "0", str(started["base"]), str(started["head"]), started["head"] == 0)

for title, counts in (
    ("instructions, cold sample", cold_counts), ("instructions, hook sample", hook_counts), ("instructions, growing inputs", shape_counts),
    ("bytes allocated, cold sample", cold_bytes), ("bytes allocated, growing inputs", shape_bytes),
):
    base, head = (sum(counts[side].values()) for side in SIDES)
    report("no regression: " + title, "<= %.2fx of base" % REGRESSION, millions(base), "%s (%.4fx)" % (millions(head), head / base), head <= REGRESSION * base)

# The load of the counting has passed when the wall time is measured.
whole_corpus(files)

print("wall time of alternating runs, not judged")
for name, source in at.items():
    label = "%s file, %d B" % (name, os.path.getsize(source))
    before = load()
    show("cold, " + label, alternating(RUNS, lambda binary: [cold(binary, source)]), before)
    before = load()
    show("hook, " + label, alternating(RUNS, lambda binary: [hook(binary, scratch(source))]), before)
before = load()
show("hook, p50 file, %d at once" % PARALLEL, alternating(PARALLEL_ROUNDS, lambda binary: at_once(binary, at["p50"])), before)
print("  (%d hooks at once share %d processors, so most of them wait for one)" % (PARALLEL, os.cpu_count()))

print("requirements")
table = [("requirement", "target", "merge-base", "current tree", "verdict")] + rows
widths = [max(len(row[column]) for row in table) for column in range(5)]
for row in table:
    print("  " + "  ".join(cell.ljust(width) for cell, width in zip(row, widths)))
sys.exit(1 if any(row[4] == "FAIL" for row in rows) else 0)
