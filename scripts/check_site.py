#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Check the site in `site/` and the examples it shows.

    scripts/check_site.py
        links and anchors inside the site, the same sections and code in both
        languages, code blocks that show a file (`data-source`) equal to it, and
        downloads of the version in Cargo.toml

    scripts/check_site.py --fslc FSLC --fsl-testgen BIN --node-modules DIR
        also follow the tutorial with those programs and compare every result
        the pages state (run it with the Python that has pytest)
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / "site"
REPOSITORY = "https://github.com/ymm-oss/fsl-testgen"


class Page(HTMLParser):
    def __init__(self, text):
        super().__init__()
        self.ids, self.links, self.blocks = [], [], []
        self.inside, self.source, self.data = False, None, ""
        self.feed(text)

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if "id" in attrs:
            self.ids.append(attrs["id"])
        self.links += [attrs[key] for key in ("href", "src") if key in attrs]
        if tag == "pre":
            self.inside, self.source, self.data = True, None, ""
        elif tag == "code" and self.inside:
            self.source = attrs.get("data-source")

    def handle_data(self, data):
        if self.inside:
            self.data += data

    def handle_endtag(self, tag):
        if tag == "pre":
            self.blocks.append((self.source, self.data))
            self.inside = False


def static_problems():
    pages = {path.name: Page(path.read_text(encoding="utf-8")) for path in SITE.glob("*.html")}
    for name, page in sorted(pages.items()):
        for link in page.links:
            if link.startswith(f"{REPOSITORY}/blob/main/") or link.startswith(f"{REPOSITORY}/tree/main/"):
                path = link.split("/main/", 1)[1].split("#")[0]
                if not (ROOT / path).exists():
                    yield f"{name}: {link} is not in this repository"
            if "://" in link:
                continue
            target, _, anchor = link.partition("#")
            if target and not (SITE / target).is_file():
                yield f"{name}: no file {target}"
            elif anchor and anchor not in pages[target or name].ids:
                yield f"{name}: no section {link}"
        if len(page.ids) != len(set(page.ids)):
            yield f"{name}: an id is used twice"
        for source, text in page.blocks:
            if source and text.rstrip() != (ROOT / source).read_text(encoding="utf-8").rstrip():
                yield f"{name}: the code block is not {source}"
        if name.endswith(".ja.html"):
            other = pages.get(name.replace(".ja.", ".en."))
            if other is None or (page.ids, page.blocks) != (other.ids, other.blocks):
                yield f"{name}: the English page has other sections or code"


def version_problems():
    """The documented downloads are those of the version in Cargo.toml."""
    version = re.search(r'^version = "(.*)"$', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
    for path in [ROOT / "README.md", ROOT / "skills/fsl-testgen/SKILL.md", *sorted(SITE.glob("*.html"))]:
        text = path.read_text(encoding="utf-8")
        for found in re.findall(r"ymm-oss/fsl-testgen/(?:releases/download/)?v([0-9][^/]*)/", text):
            if found != version:
                yield f"{path.relative_to(ROOT)}: a download of {found}, but this is {version}"


class Tutorial:
    def __init__(self, options):
        self.fslc = str(Path(options.fslc).resolve())
        self.testgen = str(Path(options.fsl_testgen).resolve())
        self.modules = Path(options.node_modules).resolve()
        self.problems = []

    def run(self, directory, *command, stdin=None):
        environment = {**os.environ, "PYTHONPATH": ".", "PYTHONDONTWRITEBYTECODE": "1"}
        return subprocess.run(command, cwd=directory, input=stdin, env=environment, timeout=120,
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)

    def expect(self, what, found, stated):
        if found != stated:
            self.problems.append(f"{what}: the page states {stated!r}, found {found!r}")

    def generate(self, directory, target):
        document = self.run(directory, self.fslc, "testgen-input", "stamps.fsl").stdout
        self.run(directory, self.testgen, "generate", "--target", target, "--wire-host",
                 "--out-dir", "tests", stdin=document).check_returncode()

    def drive(self, directory, depth, *adapter):
        result = json.loads(self.run(directory, self.fslc, "drive", "stamps.fsl", "--depth", str(depth),
                                     "--adapter-cmd", *adapter).stdout)
        failures = result.get("failures", [])
        return result["result"], len(failures), sorted({(f["kind"], f.get("action")) for f in failures})

    def every(self, directory, depth, *adapter):
        vectors = self.run(directory, self.fslc, "conformance", "stamps.fsl", "--depth", str(depth)).stdout
        script = ROOT / "skills/fsl-testgen/scripts/every_transition.py"
        return self.run(directory, sys.executable, str(script), *adapter, stdin=vectors).stdout.strip()

    def typescript(self, directory):
        shutil.copytree(ROOT / "examples/stamps", directory,
                        ignore=shutil.ignore_patterns("node_modules", "conformance.test.ts", "wire_host.mjs"))
        (directory / "node_modules").symlink_to(self.modules)
        blocks = Page((SITE / "start.en.html").read_text(encoding="utf-8")).blocks
        texts = [text for _, text in blocks]
        host = ("node", "tests/wire_host.mjs")
        vitest = ("node", "node_modules/vitest/vitest.mjs", "run", "--no-color")
        self.generate(directory, "vitest")
        self.expect("unwired suite", "4 failed (4)" in self.run(directory, *vitest).stdout, True)

        # The edit of step 4, as the page shows it.
        line, body = next(text for text in texts if text.startswith("import {")
                          and "makeAdapter" in text).split("\n\n")
        suite = directory / "tests/conformance.test.ts"
        text = suite.read_text(encoding="utf-8")
        start = text.index("function makeAdapter(): Adapter {")
        end = text.index("\n}", start) + 2
        suite.write_text(line + "\n" + text[:start] + body + text[end:], encoding="utf-8")

        self.expect("suite", "4 passed (4)" in self.run(directory, *vitest).stdout, True)
        cause = [("unexpected_accept", "merge")]
        self.expect("drive, depth 4", self.drive(directory, 4, *host), ("conformant", 0, []))
        self.expect("drive, depth 5", self.drive(directory, 5, *host), ("nonconformant", 6, cause))
        self.expect("every transition", self.every(directory, 8, *host) in texts, True)
        self.expect("depth 9", self.every(directory, 9, *host).split(" transitions")[0], "200 of 200")

        wrong, right = [text for text in texts if text.startswith("if (this.count(")]
        code = directory / "src/cards.ts"
        before = code.read_text(encoding="utf-8")
        self.expect("the line to fix", before.count(wrong), 1)
        if self.problems:
            return
        at = before.index(wrong, before.index("merge("))
        code.write_text(before[:at] + right + before[at + len(wrong):], encoding="utf-8")
        self.expect("fixed, drive", self.drive(directory, 5, *host), ("conformant", 0, []))
        self.expect("fixed, every transition", self.every(directory, 8, *host),
                    "200 of 200 transitions checked, 0 differ")

    def python(self, directory):
        shutil.copytree(ROOT / "examples/stamps-python", directory,
                        ignore=shutil.ignore_patterns("test_conformance.py", "wire_host.py", "__pycache__"))
        shutil.copy(ROOT / "examples/stamps/stamps.fsl", directory)
        self.generate(directory, "pytest")
        with (directory / "tests/test_conformance.py").open("a", encoding="utf-8") as suite:
            suite.write("from stamps_adapter import StampsAdapter as Adapter\n")
        run = self.run(directory, sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", "tests")
        self.expect("pytest suite", "4 passed" in run.stdout, True)
        self.expect("Python, drive", self.drive(directory, 8, sys.executable, "tests/wire_host.py"),
                    ("conformant", 0, []))


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--fslc")
    parser.add_argument("--fsl-testgen")
    parser.add_argument("--node-modules")
    options = parser.parse_args()
    programs = [options.fslc, options.fsl_testgen, options.node_modules]
    if any(programs) and not all(programs):
        parser.error("--fslc, --fsl-testgen and --node-modules go together")
    problems = [*static_problems(), *version_problems()]
    if all(programs):
        with tempfile.TemporaryDirectory() as scratch:
            tutorial = Tutorial(options)
            tutorial.typescript(Path(scratch) / "stamps")
            tutorial.python(Path(scratch) / "stamps-python")
            problems += tutorial.problems
    for problem in problems:
        print(problem)
    print(f"site: {len(problems)} problems")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
