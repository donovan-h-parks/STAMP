#!/usr/bin/env python3
"""Summarise a coverage report of STAMP's tests.

    cargo llvm-cov --workspace --release --lcov --output-path coverage.lcov
    scripts/coverage_summary.py coverage.lcov [--badge coverage.json]

Prints, as a Markdown table, the share of lines the tests run in each crate
and in all of them, and with --badge writes that share in the form
shields.io's endpoint badges read (the Coverage workflow publishes it for the
badge in README.md).

The tests' own code is left out, since it always runs and would only raise
the figure: a unit-test module inside a source file (from its
`#[cfg(test)]` to the end of the file; clippy's items_after_test_module
keeps such a module last) and a file that is a test module of its own
(declared `#[cfg(test)] mod name;`). Integration tests (crates/*/tests) are
not in the report.

Runs on the system Python of old machines too (3.6).
"""

import argparse
import collections
import json
import os
import re
import sys

MOD = re.compile(r"\s*(pub(\([a-z]+\))?\s+)?mod\s+(\w+)\s*(;|\{)")


def read_lcov(path):
    """Line counts per source file: {file: {line: count}}."""
    lines = collections.OrderedDict()
    current = None
    with open(path) as f:
        for row in f:
            if row.startswith("SF:"):
                current = lines.setdefault(row[3:].strip(), {})
            elif row.startswith("DA:") and current is not None:
                number, count = row[3:].split(",")[:2]
                current[int(number)] = int(count)
    return lines


def test_parts(path):
    """The first line of the file's unit-test module (None if it has none),
    and the files of the test modules it declares as files of their own."""
    with open(path) as f:
        source = f.read().split("\n")
    first = None
    files = []
    for i, line in enumerate(source[:-1]):
        if line.strip() != "#[cfg(test)]":
            continue
        declared = MOD.match(source[i + 1])
        if not declared:
            continue
        if declared.group(4) == ";":
            name = declared.group(3)
            here = os.path.dirname(path)
            stem = os.path.splitext(os.path.basename(path))[0]
            if stem not in ("mod", "lib", "main"):
                here = os.path.join(here, stem)
            for candidate in (name + ".rs", os.path.join(name, "mod.rs")):
                candidate = os.path.join(here, candidate)
                if os.path.exists(candidate):
                    files.append(os.path.normpath(candidate))
        elif first is None:
            first = i + 1  # the line of #[cfg(test)], counted from 1
    return first, files


def crate_of(path):
    parts = path.replace("\\", "/").split("/")
    if "crates" in parts:
        return parts[parts.index("crates") + 1]
    return None


def color(percent):
    for limit, name in ((90, "brightgreen"), (80, "green"), (70, "yellowgreen"), (60, "yellow"), (50, "orange")):
        if percent >= limit:
            return name
    return "red"


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("lcov", help="the report written by cargo llvm-cov --lcov")
    parser.add_argument("--badge", metavar="FILE", help="write the badge's JSON here")
    args = parser.parse_args()

    lines = read_lcov(args.lcov)
    test_files = set()
    starts = {}
    for path in lines:
        if os.path.exists(path):
            first, files = test_parts(path)
            starts[path] = first
            test_files.update(files)

    crates = collections.OrderedDict()
    for path in sorted(lines):
        crate = crate_of(path)
        if crate is None or os.path.normpath(path) in test_files:
            continue
        first = starts.get(path)
        covered, total = crates.setdefault(crate, [0, 0])
        for number, count in lines[path].items():
            if first is None or number < first:
                covered += count > 0
                total += 1
        crates[crate] = [covered, total]

    if not crates:
        sys.exit("no lines of STAMP's crates in " + args.lcov)
    covered = sum(c for c, _ in crates.values())
    total = sum(t for _, t in crates.values())
    percent = 100.0 * covered / total

    print("| Crate | Lines run by the tests | |")
    print("|---|---:|---:|")
    for crate, (c, t) in crates.items():
        print("| {} | {} of {} | {:.1f}% |".format(crate, c, t, 100.0 * c / t))
    print("| **All** | **{} of {}** | **{:.1f}%** |".format(covered, total, percent))

    if args.badge:
        badge = {
            "schemaVersion": 1,
            "label": "coverage",
            "message": "{:.1f}%".format(percent),
            "color": color(percent),
        }
        with open(args.badge, "w") as f:
            json.dump(badge, f)
            f.write("\n")


if __name__ == "__main__":
    main()
