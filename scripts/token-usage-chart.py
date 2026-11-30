"""Chart the tokens each task spent, from the token usage records.

Reads the body of the issue labelled token-usage-records, whose JSONL block
holds one record per branch (written by CI's job-token-usage-record.yml),
and a JSON list of pull requests (`gh pr list --json
number,title,headRefName`), which names each branch's PR. Writes one self-contained HTML page: the tokens of each
PR stacked by kind on a log scale, the same without cache reads (which are
most of every total and hide the rest), and a table. The charts scroll
sideways and open on the highlighted PR, or on the latest one.
Usage: token-usage-chart.py <issue body> <prs.json> [highlight PR]
"""

import html
import math
import json
import sys


def misbehaved(kind, value, trace):
    sys.stderr.write("%s: %s: %s\n" % (sys.argv[0], kind.__name__, value))
    sys.exit(2)


sys.excepthook = misbehaved

KINDS = [
    ("cache_read_input_tokens", "cache read", "--series-1"),
    ("cache_creation_input_tokens", "cache write", "--series-2"),
    ("output_tokens", "output", "--series-3"),
    ("input_tokens", "input", "--series-4"),
]
HEIGHT, AXIS, SLOT, BAR, RIGHT, TOP, BOTTOM = 260, 64, 18, 12, 16, 16, 64

_, fence, rest = open(sys.argv[1]).read().replace("\r\n", "\n").partition("```jsonl\n")
block, close, _ = rest.partition("```")
if not fence or not close:
    sys.stderr.write("token-usage-chart: the records issue has no jsonl block\n")
    sys.exit(2)
records = {found["branch"]: found for found in (json.loads(line) for line in block.splitlines() if line)}
prs = json.load(open(sys.argv[2]))
highlight = int(sys.argv[3]) if len(sys.argv) > 3 else None
parsed = sorted(((pr["number"], pr["title"], records.get(pr["headRefName"])) for pr in prs), key=lambda row: row[0])
rows = [(number, title, found) for number, title, found in parsed if found]
first = min((number for number, _, _ in rows), default=None)
skipped = [number for number, _, found in parsed if not found and first is not None and number > first]
if highlight in skipped:
    sys.stderr.write("#%d is not charted: no token-usage record\n" % highlight)


def ticks(low, high):
    return [m * 10**e for e in range(round(math.log10(low)), round(math.log10(high)) + 1) for m in (1, 2, 5)
            if low <= m * 10**e <= high]


def amount(value):
    return next(
        "%.3g%s" % (value / scale, suffix)
        for scale, suffix in ((1e9, "G"), (1e6, "M"), (1e3, "k"), (1, ""))
        if value >= scale or scale == 1
    )


def panel(title, kinds):
    totals = [sum(record["tokens"][key] for key, _, _ in kinds) for _, _, record in rows]
    low = 10 ** math.floor(math.log10(min((t for t in totals if t), default=1)))
    high = 10 ** math.ceil(math.log10(max(totals + [1])))
    high = high * 10 if high == low else high
    plot_h = HEIGHT - TOP - BOTTOM
    width = len(rows) * SLOT + RIGHT
    y = lambda v: TOP + plot_h - math.log10(max(v, low) / low) / math.log10(high / low) * plot_h
    axis = "".join(
        '<text class="tick" x="%d" y="%.1f" text-anchor="end">%s</text>' % (AXIS - 6, y(v) + 4, amount(v))
        for v in ticks(low, high)
    )
    grid = "".join(
        '<line class="grid%s" x1="0" x2="%d" y1="%.1f" y2="%.1f"/>'
        % ("" if math.log10(v).is_integer() else " minor", width, y(v), y(v))
        for v in ticks(low, high)
    )
    columns = "".join(
        '<g class="col%s"><title>%s</title>%s%s'
        '<text class="tick" x="%.1f" y="%d" text-anchor="end" transform="rotate(-45 %.1f %d)">#%d</text></g>'
        % (
            " highlight" if number == highlight else "",
            html.escape(
                "#%d %s\n%s\n" % (number, title, record["branch"])
                + "\n".join("%s: %s" % (label, format(record["tokens"][key], ",")) for key, label, _ in KINDS)
                + "\ntotal: %s" % format(record["total_tokens"], ",")
            ),
            '<rect class="hit" x="%d" y="%d" width="%d" height="%d"/>' % (i * SLOT, TOP, SLOT, plot_h),
            "".join(
                '<rect x="%.1f" y="%.1f" width="%d" height="%.1f" style="fill:var(%s)"/>'
                % (i * SLOT + (SLOT - BAR) / 2, y(base + value), BAR, y(base) - y(base + value), color)
                for (key, _, color), base, value in (
                    (kind, sum(record["tokens"][k] for k, _, _ in kinds[:j]), record["tokens"][kind[0]])
                    for j, kind in enumerate(kinds)
                )
                if value
            ),
            i * SLOT + SLOT / 2, HEIGHT - BOTTOM + 14, i * SLOT + SLOT / 2, HEIGHT - BOTTOM + 14,
            number,
        )
        for i, (number, title, record) in enumerate(rows)
    )
    focus = next((i for i, (number, _, _) in enumerate(rows) if number == highlight), len(rows) - 1)
    legend = "".join(
        '<span><i style="background:var(%s)"></i>%s</span>' % (color, label) for _, label, color in kinds
    )
    return (
        '<h2>%s</h2><div class="legend">%s</div><div class="panel">'
        '<svg class="axis" width="%d" height="%d" aria-hidden="true">%s</svg>'
        '<div class="scroll" data-focus="%d"><svg width="%d" height="%d" role="img" aria-label="%s">%s%s</svg></div></div>'
        % (title, legend, AXIS, HEIGHT, axis, focus * SLOT + SLOT / 2, width, HEIGHT, title + ", log scale", grid, columns)
    )


total = sum(record["total_tokens"] for _, _, record in rows)
cache_read = sum(record["tokens"]["cache_read_input_tokens"] for _, _, record in rows)
table = "".join(
    "<tr%s><td>#%d</td><td>%s</td>%s<td>%s</td><td>%s</td></tr>"
    % (
        ' class="highlight"' if number == highlight else "",
        number,
        html.escape(title),
        "".join("<td>%s</td>" % format(record["tokens"][key], ",") for key, _, _ in KINDS),
        format(record["total_tokens"], ","),
        "" if record["total_tokens_per_src_line"] is None else format(record["total_tokens_per_src_line"], ","),
    )
    for number, title, record in rows
)
print(
    """<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Token usage per task</title>
<style>
:root { color-scheme: light; --surface-1: #ffffff; --text-primary: #191919; --text-secondary: #666666;
  --grid: #e5e5e5; --series-1: #257de0; --series-2: #f47230; --series-3: #00b894; --series-4: #f2a600; }
@media (prefers-color-scheme: dark) { :root { color-scheme: dark; --surface-1: #191919; --text-primary: #efefef;
  --text-secondary: #9c9c9c; --grid: #333333; --series-1: #338ced; --series-2: #e76624; --series-3: #00a888;
  --series-4: #d28e05; } }
body { margin: 24px auto; max-width: 1000px; padding: 0 16px; background: var(--surface-1); color: var(--text-primary);
  font: 14px/1.5 system-ui, sans-serif; }
h1 { font-size: 20px; margin: 0 0 4px; } h2 { font-size: 15px; margin: 28px 0 4px; }
.lede { color: var(--text-secondary); margin: 0; }
.legend { display: flex; gap: 16px; color: var(--text-secondary); font-size: 12px; }
.legend i { display: inline-block; width: 10px; height: 10px; border-radius: 2px; margin-right: 6px; }
svg { display: block; flex: none; }
.panel { display: flex; }
.scroll { overflow-x: auto; flex: 1; }
.grid { stroke: var(--grid); stroke-width: 1; } .grid.minor { stroke-dasharray: 2 3; }
.tick { fill: var(--text-secondary); font-size: 11px; font-variant-numeric: tabular-nums; }
.hit { fill: transparent; } .col:hover .hit, .col.highlight .hit { fill: var(--grid); opacity: .5; }
.col.highlight .tick { fill: var(--text-primary); font-weight: 600; }
table { border-collapse: collapse; width: 100%%; font-size: 12px; font-variant-numeric: tabular-nums; }
th, td { padding: 4px 8px; border-bottom: 1px solid var(--grid); text-align: right; }
th:nth-child(2), td:nth-child(2) { text-align: left; }
tr.highlight td { font-weight: 600; }
</style></head><body>
<h1>Token usage per task</h1>
<p class="lede">%d PRs, %s tokens in all; cache reads are %.1f%% of them. Heights are on a log scale. Scroll sideways for earlier PRs; hover a column for its numbers.</p>
%s
%s
%s
<h2>Table</h2>
<table><tr><th>PR</th><th>Title</th>%s<th>total</th><th>per src line</th></tr>%s</table>
<script>
const panes = [...document.querySelectorAll(".scroll")];
for (const pane of panes) {
  pane.scrollLeft = Number(pane.dataset.focus) - pane.clientWidth / 2;
  pane.addEventListener("scroll", () => panes.forEach((other) => { other.scrollLeft = pane.scrollLeft; }));
}
</script>
</body></html>"""
    % (
        len(rows),
        amount(total),
        100 * cache_read / total if total else 0,
        panel("All tokens, by kind", KINDS),
        panel("Without cache reads", KINDS[1:]),
        '<p class="lede">Not charted, without a token-usage record: %s</p>' % ", ".join("#%d" % n for n in skipped)
        if skipped
        else "",
        "".join("<th>%s</th>" % label for _, label, _ in KINDS),
        table,
    )
)
