#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Print the licenses of the crates compiled into the fsl-testgen binary.

    scripts/third_party_licenses.py [--target TRIPLE ...] > THIRD-PARTY-LICENSES.txt

Reads the crates from `cargo tree` (normal dependencies only: build tools and
test dependencies are not in the binary) and copies the license files each
crate ships. Fails when a crate ships none.
"""

import argparse
import json
import pathlib
import subprocess
import sys

PATTERNS = ("LICENSE*", "LICENCE*", "COPYING*", "COPYRIGHT*", "NOTICE*", "UNLICENSE*")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--target", action="append", default=[])
    arguments = parser.parse_args()

    def cargo(*command):
        return subprocess.run(["cargo", *command], check=True, capture_output=True, text=True).stdout

    targets = [flag for target in arguments.target for flag in ("--target", target)]
    tree = cargo("tree", "--locked", "-p", "fsl-testgen", "-e", "normal,no-proc-macro",
                 "--prefix", "none", "--format", "{p}", *targets)
    used = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    packages = json.loads(cargo("metadata", "--locked", "--format-version", "1"))["packages"]
    missing = []
    print("fsl-testgen contains the following third-party crates.")
    for package in sorted(packages, key=lambda p: (p["name"], p["version"])):
        if (package["name"], "v" + package["version"]) not in used or package["source"] is None:
            continue
        root = pathlib.Path(package["manifest_path"]).parent
        files = sorted({path for pattern in PATTERNS for path in root.glob(pattern) if path.is_file()})
        if not files:
            missing.append(package["name"])
        print(f"\n{'=' * 78}\n{package['name']} {package['version']} ({package['license']})")
        if package["repository"]:
            print(package["repository"])
        for path in files:
            print(f"\n--- {path.name} ---\n\n{path.read_text(encoding='utf-8').strip()}")
    if missing:
        sys.exit("no license file in: " + ", ".join(missing))


if __name__ == "__main__":
    main()
