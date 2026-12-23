# The wire host

`fsl-testgen generate --target pytest --wire-host --out-dir DIR` writes, next
to the suite `test_conformance.py`, a second file `wire_host.py`. It puts the
suite's `Adapter` on `adapter-wire.v1`, the process form of `reset` / `step`
/ `observe` that `fslc drive` speaks, so one adapter class serves both:

```sh
fslc testgen-input counter.fsl | fsl-testgen generate --target pytest --wire-host --out-dir tests
cd tests
python3 -m pytest test_conformance.py                       # path G: the generated suite
fslc drive ../counter.fsl --adapter-cmd python3 wire_host.py  # path D: fslc drive
```

The contract is fsl-lang/fsl's `docs/design/DESIGN-adapter-wire.md`. Its schema
is copied in [`schemas/adapter-wire.v1.schema.json`](../schemas/README.md).
`--target vitest --wire-host` writes `wire_host.mjs` next to
`conformance.test.ts`, for the suite's `makeAdapter()`
([below](#the-vitest-host)), and `dart`, `kotlin`, `phpunit` and `swift` have a
host each ([below](#the-dart-kotlin-phpunit-and-swift-hosts)). All hosts keep the
same rules; this page describes them for pytest first and then says where the
others differ.

A host is rendered like the suite. It reads no spec and judges nothing:
`fslc drive` judges every answer with the Monitor. Like the suite, it is
generated for one spec; regenerate both when the spec changes.

## What the host fills in

The in-language contract of the suite is looser than the wire. The host closes
the gap the way DESIGN-adapter-wire.md ("What path G does differently, and why
it stays") prescribes. Where the result can err, it errs toward failure:

| Request | The host calls | and answers |
|---|---|---|
| `hello` | nothing | `hello` with the same `protocol` and `schema_version`, or an `error` (below) |
| `reset` | `Adapter()`, then its `reset()` | `{"ok":true}` |
| `step` | `step(action, params)` | `{"ok":false,"kind":K}` for a dict whose `ok` is `False` and whose `kind` is one of the six rejection kinds of the wire; `{"ok":false}` for such a dict with any other `kind` or none (`bad_call` is path G only); `{"ok":true}` for anything else, `None` included |
| `observe` | `observe()` | `{"state":S}` with the dict as returned, adding and dropping nothing |
| `bye` | nothing | nothing; the host exits with status 0 |

- **A step that returns nothing is accepted.** If the spec rejects that step,
  drive reports `unexpected_accept`: a missing guard still fails.
- **A kind outside the six is dropped**, not sent: the wire's `kind` is closed
  and a generated suite's is a free string.
- **An observation is not completed.** A state field `observe()` leaves out,
  or one it adds, reaches drive, which reports `protocol_violation`.
- **Errors.** An exception raised by `Adapter` is answered
  `{"error":{"message":"Type: text"}}`; a `NotImplementedError` (the
  generated, unwired `Adapter`) as `adapter not wired: …`. An observation that
  is not a dict, has a key that is not a string at any depth, or holds a value
  JSON cannot write (a `set`, `NaN`) is an `error` too. After an error drive
  ends the case and starts the next one with `reset`.
- **A new `Adapter` for every `reset`**, as every generated test makes its
  own through the `adapter` fixture. A `reset` that fails leaves no adapter:
  until a `reset` succeeds, `step` and `observe` are answered with an error.
- **The wire is a copy of stdout.** Before the adapter is imported, the host
  keeps a duplicate of file descriptor 1 for the wire and points descriptor 1
  at stderr. What the adapter writes to stdout, with `print()`, with
  `os.write(1, …)` or from a child process it starts, goes to stderr. (The
  descriptor calls exist on Windows too; this repository's tests run on
  Linux.)

`hello` is answered with an `error`, which drive reports as
`adapter_unavailable` (exit 2), when the session is not one the host was
generated for: another `protocol` or `schema_version` (the host implements
`adapter-wire.v1` `1.0.0`), another spec name, other state fields, actions
or parameters than the document had (their order does not matter), or an
action named twice. It is also answered with an `error` when `Adapter` cannot
be imported from `test_conformance.py`. Until a `hello` has succeeded, every
other request is answered with an error, and a refused `hello` ends the
session that came before it.

The host needs what the suite needs: Python 3 and pytest (the suite imports
it). It is started in the directory of `test_conformance.py` or anywhere else,
since Python puts the script's directory first on the module path. Options
that keep that directory off the path break the import, and the host then
refuses `hello`: `python -I`, `python -P` and the environment variable
`PYTHONSAFEPATH`.

## Where the suite and the wire judge a value differently

The suite compares observations with Python's `==`; drive decodes the JSON
the host writes against the spec's types. The same `observe()` can therefore
pass one and fail the other:

| `observe()` returns, for | The suite | `fslc drive` through the host |
|---|---|---|
| an `Int` field, `True` | equal to `1`: passes | JSON `true` is not an integer: `observation_ill_typed` |
| an `Int` field, `1.0` | equal to `1`: passes | JSON `1.0` has a fraction: `observation_ill_typed` |
| a `Seq` or `Set` field, a tuple `(1, 2)` | not equal to `[1, 2]`: fails | a JSON array: passes |
| a `Map` field, a dict with `int` keys | not equal to the expected string keys: fails | refused by the host with an `error` |

Return the representation the suite's `Adapter` docstring describes (`int`
for integers, `bool` for `Bool`, lists for `Seq` and `Set`, string keys for a
`Map`) and the suite and the wire agree.

## The Vitest host

```sh
fslc testgen-input counter.fsl | fsl-testgen generate --target vitest --wire-host --out-dir tests
npx vitest run                                               # path G
fslc drive counter.fsl --adapter-cmd node tests/wire_host.mjs  # path D
```

Wire `makeAdapter()` in `conformance.test.ts` and nothing else. The host needs
Node.js and the project's `vitest`, no TypeScript runner. This repository runs
it with Vitest 5 in CI; it also passed the same tests with 3.2 and 4.1.

### How it reaches the adapter

The suite's bytes are `fslc testgen`'s, so they cannot be changed to help: the
suite does not export its adapter, and importing it outside Vitest fails. The
host loads the suite through Vite, which Vitest brings with it
(`createViteServer` of `vitest/node`). On the copy in memory it adds one line
that exports `adapter` and `makeAdapter`, and it answers the suite's
`import … from "vitest"` with an empty `test`, so that no test runs. The file
on disk does not change.

The alternatives, and why not:

- **A second `makeAdapter()` in the host.** No loading trick, but a second
  binding to edit after every regeneration, which can come to name another
  adapter than the suite's. It also needs a TypeScript runner such as `tsx`,
  which resolves imports in its own way and not with the project's
  configuration.
- **A host that is itself a Vitest test.** It could import the adapter the way
  the suite does, but Vitest owns stdin and stdout and reports the run as a
  test, and the suite's `makeAdapter()` would still not be exported.
- **Cutting `makeAdapter()` out of the source text.** It breaks as soon as the
  user adds an import or a helper.

The host uses the nearest `vitest.config.*` or `vite.config.*`, looking from its
own directory upwards, so aliases and Vite plugins work as they do for the suite.
It sets `VITEST` and `NODE_ENV=test` as Vitest does. What belongs to the test
runner is not applied: `setupFiles`, `globalSetup`, `environment` (`jsdom`),
`test.alias`, `test.env`, and `vi` or `expect` used by the adapter.

### Where it differs from the pytest host

- **One adapter for the session.** The suite calls `makeAdapter()` once, when it
  is loaded, followed by one `reset()` and one `observe()`, and then only
  `reset()` before every test. The host uses that same adapter and calls
  `reset()` for every `reset`. State that `reset()` forgets to clear is found by
  drive, as by the suite; a new adapter each time would hide it.
- **An unwired suite** (`makeAdapter()` throws) answers `hello`, then every
  `reset` with `adapter not wired: …`, also when it was generated with
  `--allow-unwired`. A suite that cannot be loaded, or a missing `vitest`, is an
  `error` to `hello`.
- **A Promise is an error.** The suite's `Adapter` is synchronous. A Promise
  from `step` is not a rejection and would otherwise count as accepted.
- **An observation must be plain JSON values.** `JSON.stringify` writes `NaN`
  and an `undefined` array element as `null`, which is what an `Option` without
  a value is, and a `Map` or a `Set` as `{}`. The host answers these, an
  `undefined` member, a `bigint` and an instance of a class with an `error` that
  names the place.
- **A child process.** Node.js cannot redirect its own file descriptor 1. The
  host starts itself again with descriptor 1 on stderr and the wire on
  descriptor 3, so `console.log`, a raw write and the output of a child process
  all go to stderr.

The suite and drive judge these values differently:

| `observe()` returns | The suite | `fslc drive` through the host |
|---|---|---|
| an instance of a class for a struct or a `Map` | compares its fields: can pass | refused by the host with an `error` |
| `-0` for an `Int` field | not strictly equal to `0`: fails | JSON `0`: passes |

## The Dart, Kotlin, PHPUnit and Swift hosts

| `--target` | Files next to the suite | Before the first run | `--adapter-cmd` |
|---|---|---|---|
| `dart` | `wire_host.dart` | nothing | `dart test/wire_host.dart` |
| `kotlin` | `WireHost.kt` | compile the tests | `java -cp CLASSPATH FslWireHost` |
| `phpunit` | `wire_host.php` | nothing | `php tests/wire_host.php` |
| `swift` | `WireHost.swift`, `wire_host.sh` | `swift build --build-tests` | `sh Tests/APPTests/wire_host.sh` |

Wire `makeAdapter()` in the suite and nothing else. For every `reset` the host
calls `makeAdapter()` and then that adapter's `reset()`, as every generated test
does. Until it is wired, every `reset` is answered with `adapter not wired: …`,
also when the suite was generated with `--allow-unwired`.

They are tested on Linux, and those of Dart and Swift on macOS too. The Dart,
PHPUnit and Swift hosts need a Unix system; the Kotlin host needs only a JVM.

### Dart

The host imports `conformance_test.dart` and calls its `makeAdapter()`. No test
runs. `package:test` does not take `wire_host.dart` for a test file, because its
name does not end in `_test.dart`. A `Future` from the adapter is an error: the
suite's `Adapter` is synchronous.

### Kotlin

`CLASSPATH` is the runtime class path of the tests: the compiled test classes,
the compiled main classes and the dependencies. In a Gradle project a task
prints it:

```kotlin
// build.gradle.kts
tasks.register("printTestClasspath") {
    dependsOn("testClasses")
    val path = sourceSets["test"].runtimeClasspath
    doLast { println(path.asPath) }
}
```

```sh
fslc drive counter.fsl --adapter-cmd java -cp "$(./gradlew -q printTestClasspath)" FslWireHost
```

If you give the suite a `package` line, give `WireHost.kt` the same one, and put
the package in front of `FslWireHost` on the command line. An integer is passed
to the adapter as an `Int`, and as a `Long` when it does not fit.

A JVM cannot redirect its own file descriptors. What the adapter prints goes to
stderr, but a child process that inherits stdout writes on the wire, and drive
reports `protocol_violation`.

### PHPUnit

`makeAdapter()` is a protected method of the generated test case, so the host
calls it through reflection. It loads the nearest `vendor/autoload.php`, looking
from its own directory upwards. For another bootstrap file, or a PHPUnit phar,
name it: `php tests/wire_host.php tests/bootstrap.php`. The configuration of
`phpunit.xml` is not read.

A PHP array is a list and a map at once, and `json_encode()` writes the map
`[0 => 1, 1 => 0]` as a list. The host knows from the spec which places are maps
and writes those as JSON objects.

### Swift

The adapter lives in a test target, which no other program can import. The host
is therefore a test, `fslWireHost()`, which an ordinary `swift test` skips.
`swift test` gives a test an empty stdin and prints its own lines on stdout, so
`wire_host.sh` starts that test and passes the requests and the responses through
two named pipes.

- Build first, and again after every change: `swift build --build-tests`. The
  script does not build, because drive waits 10 seconds for an answer. Its
  arguments are passed to `swift test` (`-c release`, for example); build with
  the same ones.
- SwiftPM reports `wire_host.sh` as an unhandled file. Exclude it in
  `Package.swift`: `.testTarget(name: "APPTests", exclude: ["wire_host.sh"])`.
- The generated `Adapter` protocol cannot throw. A trap in the adapter, such as
  `fatalError`, ends the process, and drive reports `adapter_crash`.
- `swift test` runs a test in a process group of its own, which drive does not
  reach when it stops an adapter that does not answer. The host watches the
  script and ends with it.
- An Xcode project without a `Package.swift` is not supported.

## Which targets have a host

Every built-in target. With an external target `--wire-host` is a usage error
(exit code 2): plugin protocol 1 has no such option. A plugin that has a host
returns it as one more file ([PLUGIN.md](PLUGIN.md)).

The `vitest`, `swift`, `kotlin`, `dart` and `phpunit` suites are byte for byte
what `fslc testgen` prints, and a host does not change them.

## Tests

`crates/fsl-testgen/tests/wire_host.rs` runs the generated hosts in their
languages: every response is checked against the `reply_to_*` definition of its
request in the schema copy, and each rule above has a request that shows it. It
also runs the generated suites on `counter.fsl`, the spec of fsl's `fslc drive`
reference adapter (`crates/fsl-testgen/tests/wire_host/`). Only the
tests of the pytest host run by default. The others need their language or
fsl-lang/fsl; [the directory's README](../crates/fsl-testgen/tests/wire_host/README.md)
says how to run them.

They run `fslc drive` through each host for the correct adapter and the four
broken ones, and run drive with fsl's direct process adapter
(`counter_adapter.py`) for the same variants: the `drive.v1` documents are equal
for every variant. (Swift's adapter cannot throw: there the variant that throws
is an `adapter_crash`.) A second spec, `shapes.fsl`, has a state field of every
kind of type, and its adapter in Dart, Kotlin, PHP and Swift is conformant. The
tests also check that the schema copy and the checked-in
counter input are what that fsl has.
