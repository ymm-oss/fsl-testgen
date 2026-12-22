# fsl-testgen

Conformance-test generators for [FSL](https://gitlab.com/fsl-lang/fsl) specs.
**[Guide and tutorial](https://ymm-oss.github.io/fsl-testgen/)** (English and
Japanese).

`fslc`, the FSL compiler, checks a spec and writes everything a test generator
needs into one JSON document, `testgen-input.v1`. `fsl-testgen` turns that
document into a test suite for your language and test framework. The meaning
of the spec stays in `fslc`; this repository only renders.

```sh
fslc testgen-input cart.fsl | fsl-testgen generate --target vitest -o cart.conformance.test.ts
```

`fslc testgen-input` prints a document only after its gate has passed (bounded
verification, scenarios, the refinement fold and a violation-free walk), so a
suite is generated only for a spec that passed. `fsl-testgen` never reads the
spec itself.

## Installing

With Node.js 18 or later, `npx` downloads the release and runs it:

```sh
npx --allow-remote=root https://github.com/ymm-oss/fsl-testgen/releases/download/v0.2.1/fsl-testgen-npm.tgz --version
```

To keep one version in a project, install it, and call it as `npx fsl-testgen`:

```sh
npm install --save-dev --allow-remote=root https://github.com/ymm-oss/fsl-testgen/releases/download/v0.2.1/fsl-testgen-npm.tgz
```

The file holds the executables of all four platforms below and runs no install
script. `fsl-testgen` is not in the npm registry, so `npx fsl-testgen` works
only after that install. npm 12 refuses packages from a URL without
`--allow-remote=root`; for `npm ci`, put `allow-remote=root` in the project's
`.npmrc`. Keep the version in the URL: npm does not download the same URL twice.

### The executable alone

Each [release](https://github.com/ymm-oss/fsl-testgen/releases) has one
executable per platform, with its SHA-256 in a file next to it:

| Platform | File |
|---|---|
| Linux x86-64 | `fsl-testgen-linux-x64` |
| Linux arm64 | `fsl-testgen-linux-arm64` |
| macOS, Apple silicon | `fsl-testgen-macos-arm64` |
| Windows x86-64 | `fsl-testgen-windows-x64.exe` |

```sh
file=fsl-testgen-linux-x64
url=https://github.com/ymm-oss/fsl-testgen/releases/latest/download
curl -fsSLO "$url/$file" && curl -fsSLO "$url/$file.sha256"
sha256sum -c "$file.sha256"        # macOS: shasum -a 256 -c "$file.sha256"
mkdir -p ~/.local/bin && install -m 755 "$file" ~/.local/bin/fsl-testgen
```

The macOS binary is not signed with an Apple Developer ID. A file downloaded
with `curl` runs; one downloaded with a browser is blocked until you run
`xattr -d com.apple.quarantine` on it. For any other platform,
[build it](#building).

You also need [`fslc`](https://gitlab.com/fsl-lang/fsl), which writes the
document `fsl-testgen` reads. The npm package named `fslc` is an unrelated
project.

### Agent skill

[`skills/fsl-testgen/`](skills/fsl-testgen/SKILL.md) teaches a coding agent to
generate a suite, write its adapter and run it through `fslc drive`. For Claude
Code, unpack it from the release into your skills directory:

```sh
mkdir -p ~/.claude/skills
curl -fsSL https://github.com/ymm-oss/fsl-testgen/releases/latest/download/fsl-testgen-skill.tar.gz | tar -xz -C ~/.claude/skills
```

## Targets

| Target | Framework | `--allow-unwired` |
|---|---|---|
| `pytest` | pytest | skips |
| `vitest` | Vitest (TypeScript) | skips |
| `swift` | Swift Testing | skips |
| `kotlin` | kotlin.test | refused: kotlin.test has no portable runtime skip |
| `dart` | package:test | skips |
| `phpunit` | PHPUnit 10+ | skips |

`fsl-testgen targets` lists them. Any other target is an external executable:
see [Plugins](#plugins).

Every generated suite has an adapter for you to connect to your implementation
(`reset`, `step`, `observe`). Until the adapter is wired, every generated test
**fails**: a suite that never calls the implementation is not evidence that it
conforms. `--allow-unwired` generates a suite that skips instead.

Every generated suite is self-contained: the expected states of the scenarios
and of a fixed walk are baked into it, and it needs neither the spec nor `fslc`
when it runs. Regenerate it when the spec changes.

The output of `vitest`, `swift`, `kotlin`, `dart` and `phpunit` is
byte-for-byte what `fslc testgen --target T` prints for the same spec; the
tests and `scripts/compare_with_fslc.py` check it. That is why their generated
text still names `fslc testgen` in places. `pytest` is the exception: the suite
`fslc testgen` prints imports the unpublished `fslc.runtime`, the one generated
here does not. [docs/PYTEST.md](docs/PYTEST.md) says what that changes and what
the old suite checked that the new one cannot.

## Driving the same adapter with `fslc drive`

`fslc drive` steps an implementation through the spec's test plan and judges
every answer with the Monitor while it runs. It talks to a process adapter
over `adapter-wire.v1`, JSON lines on stdin and stdout. With `--wire-host`,
every built-in target also writes a wire host, which puts the suite's adapter on
that wire, so the adapter is written once:

```sh
fslc testgen-input cart.fsl | fsl-testgen generate --target pytest --wire-host --out-dir tests
fslc drive cart.fsl --adapter-cmd python3 tests/wire_host.py
```

| Target | `--adapter-cmd` |
|---|---|
| `pytest` | `python3 tests/wire_host.py` |
| `vitest` | `node tests/wire_host.mjs` |
| `dart` | `dart test/wire_host.dart` |
| `kotlin` | `java -cp CLASSPATH FslWireHost` |
| `phpunit` | `php tests/wire_host.php` |
| `swift` | `sh Tests/APPTests/wire_host.sh`, after `swift build --build-tests` |

The wire is stricter than the suite. The host fills in what the suite leaves
open (a step that returns nothing is accepted, a rejection kind the wire does
not know is dropped, an exception is an error) and judges nothing.
[docs/WIRE-HOST.md](docs/WIRE-HOST.md) has the rules, and what each
language needs.

## Command line

```
fsl-testgen generate --target TARGET [--input FILE] [-o FILE | --out-dir DIR]
                     [--allow-unwired] [--wire-host] [--spec-path PATH]
                     [--plugin-timeout SECONDS]
fsl-testgen targets
fsl-testgen plugin-check [--timeout SECONDS] COMMAND [ARGUMENT...]
fsl-testgen --version
```

- `--input FILE`: the `testgen-input.v1` document. Without it the document is
  read from stdin.
- `-o FILE`: write the suite to `FILE` instead of stdout. The file is replaced
  as a whole or not at all. The directory must exist.
- `--out-dir DIR`: write every generated file under the existing directory
  `DIR`, each under the name the target gives it (`test_conformance.py`,
  `conformance.test.ts`, `ConformanceTests.swift`, `<Spec>ConformanceTest.kt`,
  `conformance_test.dart`, `<Spec>ConformanceTest.php`). Needed for a target
  that generates more than one file.
- `--wire-host`: also write the suite's wire host, a second file that lets
  `fslc drive` drive the same adapter (below). Needs `--out-dir`.
  Every built-in target has one.
- `--spec-path PATH`: where the spec is. The document records only the file
  name of the spec (`source.name`). No built-in target reads the option: no
  built-in suite refers to the spec. A plugin is told.
- `--plugin-timeout SECONDS`: how long an external target may take (60 by
  default).

### Exit codes and errors

| Code | `kind` | Meaning |
|---|---|---|
| 0 | | generated |
| 2 | `usage` | bad arguments, or a target that does not exist |
| 3 | `input` | the document is not JSON, has a `schema_version` this release does not list, or failed a cross-check |
| 4 | `target` | the target refused the options or the document |
| 5 | `io` | the input could not be read or the output written |
| 6 | `plugin` | an external target broke the protocol: it could not be started, exited non-zero, ran out of time, or answered with something `fsl-testgen` refuses |
| 7 | `config` | `fsl-testgen.toml` is invalid, or names a built-in target |

A failure prints nothing on stdout and one JSON object on one line of stderr:

```json
{"result":"error","kind":"input","message":"unsupported testgen-input schema_version '2.0.0'; accepted: '1.0.0'"}
```

With `-o`, success prints `{"result":"generated","target":…,"spec":…,"output":…}`
on stdout; with `--out-dir`, `"out_dir"` and the list of `"files"` instead of
`"output"`. Nothing is written unless the exit code is 0.

`plugin-check` is a report for people: one line per check on stdout, exit code
0 when every check passed and 1 when one failed.

## Plugins

A target that is not built in is an executable: `fsl-testgen-target-NAME` on
`PATH`, or a command named in `fsl-testgen.toml`:

```toml
[targets.go]
command = ["python3", "tools/fsl_testgen_go.py"]
```

`fsl-testgen` checks the document, sends `{protocol, input, options}` to the
executable's standard input, reads `{protocol, files, diagnostics}` from its
standard output, checks that, and does the writing itself. A plugin is never
started for a document that failed a cross-check, cannot write outside the
output directory, and cannot replace a built-in target.

[docs/PLUGIN.md](docs/PLUGIN.md) is the protocol, with its two JSON Schemas in
[`schemas/`](schemas/README.md) and an example in
[`examples/unittest-plugin/`](examples/unittest-plugin). `fsl-testgen
plugin-check COMMAND` checks what can be checked mechanically about a plugin,
and says what cannot: above all, that the suite it generates fails while its
adapter is not wired.

## Compatibility with the contract

`fsl-testgen` reads `testgen-input.v1`
(`https://fsl.dev/schemas/fslc/kernel/testgen-input.v1.schema.json`, vendored
in [`schemas/`](schemas/README.md)).

- Only the `schema_version`s the vendored schema lists are accepted (`1.0.0`
  today); any other version, of this major or another, is rejected with exit
  code 3. This follows the rule in "Versioning and compatibility" of
  [`docs/design/DESIGN-kernel-contract.md`](https://gitlab.com/fsl-lang/fsl/-/blob/main/docs/design/DESIGN-kernel-contract.md#versioning-and-compatibility)
  in fsl-lang/fsl: the schema lists every published minor, and a reader accepts
  exactly the versions it implements. A document of a later minor waits for a
  release of `fsl-testgen` that lists it, rather than being half-read.
- The order of object members is part of the contract: suites print states,
  parameters and scenarios in the order given. The document is parsed with the
  order preserved.
- Before a target runs, the document goes through the same cross-checks `fslc`
  applies to its own emitters' input: `spec`, `walk.spec` and
  `kernel.spec.name` agree; scenarios and the walk name only state fields of
  `state` and actions and parameters of `actions`; `state` and `actions` agree
  with `kernel` when there is one; `kernel` is `null` only for a compose root;
  scenarios are in normalized order. A document that fails is rejected (exit
  code 3) and no target sees it.
- `spec` must be a plain identifier (`[A-Za-z_][A-Za-z0-9_]*`). It is the one
  name targets write outside a string literal (Kotlin and PHPUnit name the
  generated class after it), so a document with any other spelling is rejected
  (exit code 3) before a target or plugin runs, and nothing is written. `fslc`
  never emits such a name; the check is for documents made by other means.
- `test_plan`, when present, is a `test-plan.v1` 1.0.0 plan (a focused plan,
  1.1.0 or 1.2.0, is rejected). It is checked for shape and otherwise not used.
- `fslc domain testgen` applies post-processing that is not part of
  `testgen-input.v1`; a domain document is generated here as any other.

## Building

```sh
cargo build --release      # the binary is target/release/fsl-testgen
cargo test
```

The toolchain is pinned in `rust-toolchain.toml`.

## License

Apache-2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
