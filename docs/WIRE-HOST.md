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
The host is rendered like the suite. It reads no spec and judges nothing:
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

## Which targets have a host

Only `pytest`. `--wire-host` with any other built-in target is refused
(exit code 4, `target`), and with an external target it is a usage error
(exit code 2): plugin protocol 1 has no such option. A plugin that has a host
returns it as one more file ([PLUGIN.md](PLUGIN.md)).

The `vitest`, `swift`, `kotlin`, `dart` and `phpunit` suites are byte for byte
what `fslc testgen` prints, and a host must not change them. In two of them a
second file cannot reach the adapter at all: the Vitest suite's
`makeAdapter()` is not exported, and the Swift suite's lives in a test target,
which no executable can import. The other three could be reached from a second
file (a top-level Kotlin function, a Dart import, a PHPUnit subclass). Each is
a host of its own, tested by running it through `fslc drive`; that needs the
toolchains these tests do not have yet.

## Tests

`crates/fsl-testgen/tests/wire_host.rs` runs the generated host with Python:
every response is checked against the `reply_to_*` definition of its request
in the schema copy, and each rule above has a request that shows it. It also
runs the generated suite on `counter.fsl`, the spec of fsl's `fslc drive`
reference adapter (`crates/fsl-testgen/tests/wire_host/`). One test needs
fsl-lang/fsl and is ignored by default:

```sh
FSLC=path/to/fslc FSL_ROOT=path/to/fsl cargo test --test wire_host -- --ignored
```

It runs `fslc drive` through the host for the correct class and the four
broken ones, and runs drive with fsl's direct process adapter
(`counter_adapter.py`) for the same variants: the two `drive.v1` documents
are equal for every variant. It also checks that the schema copy and the
checked-in counter input are what that fsl has.
