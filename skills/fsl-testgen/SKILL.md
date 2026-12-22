---
name: fsl-testgen
description: Test an implementation against an FSL spec. Use to generate a conformance suite with fsl-testgen (pytest, Vitest, Swift Testing, kotlin.test, Dart, PHPUnit), to write or fix the Adapter (reset/step/observe) that connects it to real code, to run the same adapter through `fslc drive`, to regenerate a suite after a spec change, or to add a target as a plugin. Not for writing or verifying the spec itself.
---

# fsl-testgen — from a verified spec to tests of real code

`fslc testgen-input` checks a spec and writes one JSON document;
`fsl-testgen generate` turns it into a test suite; you write the **Adapter**
that connects the suite to the implementation. The suite is evidence only when
the adapter calls the real code.

Two ways to run an adapter:

| | Generated suite | `fslc drive` |
|---|---|---|
| Runs as | an ordinary test file in your test framework | a process that `fslc` talks to |
| Checks | reachable scenarios, forbidden scenarios, one fixed walk | every planned case, **including steps the spec rejects**, and the walk |
| Needs when it runs | the test framework | `fslc` and the spec |

The suite asserts a rejection only for the `forbidden` scenarios the spec
declares. A missing guard can therefore pass the suite; `fslc drive` reports it
as `unexpected_accept`. Run both when you can.

## Before you start

- `fslc --version` and `fsl-testgen --version`. If one is missing, say so and
  point to <https://gitlab.com/fsl-lang/fsl> and
  <https://github.com/ymm-oss/fsl-testgen/releases>; do not write a suite by
  hand instead.
- **Choose the spec at the layer of the implementation.** Use the design-layer
  spec if there is one. A lower layer may add steps or guards, so the positive
  scenarios of an upper layer can fail a correct implementation.
- Read the spec: its state fields, actions, parameters, `requires`, and `init`.
- Find the implementation's entry points. If an action has none, stop and tell
  the user: it is a gap, not something to simulate in the adapter.

## Workflow

### 1. Generate

```sh
set -o pipefail
fslc testgen-input spec.fsl | fsl-testgen generate --target vitest -o tests/spec.conformance.test.ts
```

`fsl-testgen targets` lists the targets. For `pytest`, prefer `--out-dir DIR
--wire-host`: it also writes `wire_host.py`, which step 5 uses.

When `fslc testgen-input` fails it prints its result instead of a document, and
the pipe hides it: you only see an `input` error from `fsl-testgen`. Run
`fslc testgen-input spec.fsl` alone and read the result.

- `violated`: the spec is wrong. Fix the spec, not the tests.
- `unknown_budget`: raise the option it names or narrow the domains.

### 2. Confirm it fails

Run the suite before wiring anything. Every test must fail with "adapter not
wired". Never use `--allow-unwired` to get a green run.

### 3. Write the adapter

Keep it in its own file, so regenerating never deletes it, and bind it with one
small edit in the generated file. [references/adapters.md](references/adapters.md)
has the edit for each target, the value shapes and complete examples. **Read it
before writing the adapter.**

The rules that decide whether the result means anything:

1. **`step` calls the real code and nothing else.** No spec logic: do not check
   `requires` in the adapter, do not compute the expected state, do not skip a
   step because it "cannot happen".
2. **`observe` reads the implementation's state.** Do not return values the
   adapter remembered from `step`. If a field cannot be read, tell the user.
3. **A rejection comes from the implementation.** Turn its own refusal (an
   exception, an error result, HTTP 409) into `{ok: false, kind:
   "requires_failed"}`. Catch only that refusal; let any other error escape.
4. **An unknown action raises an error.**
5. **`reset` gives a fresh initial state** every time: new objects, an emptied
   database, a fixed clock.
6. **`observe` returns every state field.** Most suites compare only what a
   scenario mentions, so a missing field can go unnoticed there; `fslc drive`
   refuses it.

### 4. Run it and read the failures

| Symptom | First suspect |
|---|---|
| "adapter not wired" | the binding edit is missing, or `reset` / `observe` raises |
| every test fails at the first comparison | `reset`, or the shape of `observe` |
| one field always differs | the projection of that field in `observe` |
| a forbidden scenario fails | the implementation accepted it, or `step` does not return the rejection |
| the walk fails at step N | the implementation's behavior for that action in the state before it |

A failure is a difference between spec and implementation. Decide which one is
right from the requirement, and ask the user when it does not say. Do not edit
expected values in the generated file, delete a scenario, or loosen the adapter
to get a pass.

### 5. Drive the same adapter

```sh
fslc drive spec.fsl --adapter-cmd python3 tests/wire_host.py
```

`--adapter-cmd` takes the rest of the line, so put it last. Only `pytest` has a
generated host; for another language write a small process adapter around the
same class ([references/adapters.md](references/adapters.md#a-process-adapter)).
`fslc drive` refuses a `compose` spec: drive its components.

| Result | Meaning |
|---|---|
| `conformant` (exit 0) | every case agreed |
| `nonconformant` (exit 1) | read `failures[].kind` with the action and parameters |
| `unknown_budget` (exit 1) | not finished; not a pass |
| `error` (exit 2) | the run did not happen, for example `adapter_unavailable` or `gate_failed` |

| `failures[].kind` | Means |
|---|---|
| `unexpected_accept` | a guard is missing in the implementation |
| `unexpected_reject` | the implementation refuses what the spec allows |
| `initial_state_mismatch`, `state_mismatch` | a wrong state after `reset` or after a step |
| `observation_ill_typed`, `protocol_violation` | usually the adapter: a wrong value shape, or a missing or extra field |
| `adapter_error`, `adapter_crash`, `adapter_timeout` | an exception, a dead process, no answer in time |

### 6. Show that the tests can fail

Break the implementation in one place (drop one guard, or skip one update), run
again, see a failure, then restore it. A dropped guard shows in `fslc drive`
but may pass the generated suite; with the suite alone, skip an update. If
nothing fails, the adapter is not exercising the code. Restore the code and
check that the tree has no leftover change.

### 7. Regenerate when the spec changes

A suite is a snapshot: it does not notice that the spec moved on. Run step 1
again, redo the binding edit, and regenerate `wire_host.py` with the suite. If
the edit is forgotten every test fails as unwired, so nothing passes silently.
In CI, regenerate and compare with the committed file, or run `fslc drive`,
which always reads the current spec.

## Report

- Say which spec, layer, `fslc` version and target you used, the number of
  tests, the result of `fslc drive`, and what step 6 broke.
- List the state fields and actions that are not connected to real code.
- Say what was not checked. The runs are finite and step one action at a time:
  they do not prove the implementation, do not check liveness (`leadsTo`), and
  do not cover concurrency or a crash inside one action.

## Another framework

A target that is not built in is an executable, not a change to `fsl-testgen`.
Follow [docs/PLUGIN.md](https://github.com/ymm-oss/fsl-testgen/blob/main/docs/PLUGIN.md)
and check it with `fsl-testgen plugin-check COMMAND`. The suite it generates
must fail while its adapter is not wired.
