#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Compare `fsl-testgen generate` with `fslc testgen` over a tree of specs.

    scripts/compare_with_fslc.py --fslc FSLC --fsl-testgen FSL_TESTGEN \\
        --fsl-root PATH/TO/fsl [--depth 4] [--jobs N] [DIR ...]

For every `.fsl` file under the directories (default: specs examples,
relative to --fsl-root) this asks fslc for the `testgen-input.v1` document
and, when the gate lets it through, compares the bytes of every frozen target,
with and without --allow-unwired, against what fsl-testgen generates from the
document alone. Refusals are compared by message. Exit code 1 when anything
differs, or when no spec passed the gate and nothing was compared.
"""

import argparse
import collections
import concurrent.futures
import json
import os
import pathlib
import subprocess
import sys

# Targets whose output is frozen to `fslc testgen`'s bytes. pytest is not one
# of them: its suite is baked here and differs from fslc's on purpose.
FROZEN_TARGETS = ["vitest", "swift", "kotlin", "dart", "phpunit"]


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--fslc", required=True, type=pathlib.Path)
    parser.add_argument("--fsl-testgen", required=True, type=pathlib.Path)
    parser.add_argument("--fsl-root", required=True, type=pathlib.Path)
    parser.add_argument("--depth", default="4")
    parser.add_argument("--targets", default=",".join(FROZEN_TARGETS))
    parser.add_argument("--jobs", type=int, default=os.cpu_count() or 1,
                        help="specs compared at the same time (default: the number of CPUs)")
    parser.add_argument("directories", nargs="*", default=["specs", "examples"])
    arguments = parser.parse_args()
    root = arguments.fsl_root.resolve()
    fslc = str(arguments.fslc.resolve())
    testgen = str(arguments.fsl_testgen.resolve())
    targets = arguments.targets.split(",")

    def run(command, stdin=None):
        return subprocess.run(command, cwd=root, input=stdin, capture_output=True, check=False)

    specs = sorted(
        str(path.relative_to(root))
        for directory in arguments.directories
        for path in (root / directory).rglob("*.fsl")
    )

    def compare(spec):
        """The gate's exit code, and (kind, message) for every comparison."""
        document = run([fslc, "testgen-input", spec, "--depth", arguments.depth])
        if document.returncode != 0:
            return document.returncode, []
        outcomes = []
        for target in targets:
            for flags in ([], ["--allow-unwired"]):
                label = " ".join([spec, target, *flags])
                theirs = run([fslc, "testgen", spec, "--depth", arguments.depth,
                              "--target", target, *flags])
                ours = run([testgen, "generate", "--target", target, "--spec-path", spec, *flags],
                           stdin=document.stdout)
                if theirs.returncode == 0 and ours.returncode == 0:
                    if theirs.stdout == ours.stdout:
                        outcomes.append(("identical", None))
                    else:
                        outcomes.append(("different", f"{label}: bytes differ"))
                elif theirs.returncode == 2 and ours.returncode == 4:
                    theirs_message = json.loads(theirs.stdout)["message"]
                    ours_message = json.loads(ours.stderr)["message"]
                    if theirs_message == ours_message:
                        outcomes.append(("refused", None))
                    else:
                        outcomes.append((
                            "different",
                            f"{label}: refusal differs: {theirs_message!r} / {ours_message!r}"))
                else:
                    outcomes.append((
                        "different",
                        f"{label}: fslc exit {theirs.returncode}, fsl-testgen exit "
                        f"{ours.returncode}: {ours.stderr.decode().strip()}"))
        return 0, outcomes

    # Each comparison is two child processes, so threads are enough. `map`
    # keeps the order of the specs, and with it the order of the report.
    with concurrent.futures.ThreadPoolExecutor(arguments.jobs) as pool:
        results = list(pool.map(compare, specs))
    gate_rejected = collections.Counter(code for code, _ in results if code != 0)
    accepted = sum(code == 0 for code, _ in results)
    outcomes = [outcome for _, found in results for outcome in found]
    compared = len(outcomes)
    identical = sum(kind == "identical" for kind, _ in outcomes)
    refused = sum(kind == "refused" for kind, _ in outcomes)
    differences = [message for kind, message in outcomes if kind == "different"]
    print(f"specs: {len(specs)}")
    print(f"accepted by the gate: {accepted}")
    print("rejected by the gate: "
          + (", ".join(f"{count} with exit {code}" for code, count in sorted(gate_rejected.items()))
             or "0"))
    print(f"comparisons: {compared}")
    print(f"byte-identical: {identical}")
    print(f"refusals with the same message: {refused}")
    print(f"differences: {len(differences)}")
    for difference in differences:
        print(f"  {difference}")
    if not compared:
        sys.exit("nothing was compared: no spec passed the gate")
    sys.exit(1 if differences else 0)


if __name__ == "__main__":
    main()
