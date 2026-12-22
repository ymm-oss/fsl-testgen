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
as `unexpected_accept`. Run both when you can, even if the user asked only for
the suite: a passing suite with no `forbidden` test says nothing about guards.

## Before you start

- `fslc --version` and `fsl-testgen --version`. If `fsl-testgen` is a dependency
  in the project's `package.json`, call it as `npx --no-install fsl-testgen`
  everywhere below. If one is missing, say so and point to
  <https://gitlab.com/fsl-lang/fsl> and
  <https://github.com/ymm-oss/fsl-testgen#installing>; do not write a suite by
  hand instead, and do not install `fslc` or `fsl-testgen` from the npm registry
  (that `fslc` is an unrelated program, and `fsl-testgen` is not there).
- **Choose the spec at the layer of the implementation.** Use the design-layer
  spec if there is one. A lower layer may add steps or guards, so the positive
  scenarios of an upper layer can fail a correct implementation. When there is
  one kernel `spec` and no layers, use it and say so.
- **Look for limits.** A constant or range such as `MAX_EVENTS = 3` may be a real
  requirement or only keep the model finite. Note which guards depend on one.
- Read the spec: its state fields, actions, parameters, `requires`, and `init`.
- Find the implementation's entry points. If an action has none, stop and tell
  the user: it is a gap, not something to simulate in the adapter.

## Workflow

### 1. Generate

```sh
set -o pipefail
mkdir -p tests
fslc testgen-input spec.fsl | fsl-testgen generate --target vitest -o tests/spec.conformance.test.ts
```

`fsl-testgen targets` lists the targets. Prefer
`--out-dir DIR --wire-host`: it writes the suite and next to it a wire host
(`wire_host.py` for `pytest`, `wire_host.mjs` for `vitest`), which step 5 uses.
The names are fixed, so give each spec its own directory.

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
   step because it "cannot happen". Setting an input that the spec leaves out is
   fine: `return_late` may move the clock past the due date before the call.
2. **`observe` reads the implementation's state.** The adapter may keep the
   inputs it sent and the output the implementation gave. It must not keep its
   own idea of what the state should be. If a field cannot be read, tell the
   user.
3. **A rejection comes from the implementation.** Turn its own refusal (an
   exception, an error result, HTTP 409) into `{ok: false, kind:
   "requires_failed"}`. Catch only that refusal; let any other error escape.
   If the implementation ignores the request without saying so, decide it from
   what it reports afterwards, and mention this in the report. An action whose
   subject is a refusal (`reject_order`) is a success when it was carried out.
4. **An unknown action raises an error.**
5. **`reset` gives a fresh initial state** every time: new objects, an emptied
   database, a fixed clock.
6. **`observe` returns every state field.** Most suites compare only what a
   scenario mentions, so a missing field can go unnoticed there; `fslc drive`
   refuses it.

### 4. Run it and read the failures

First see whether the spec declares a `forbidden` scenario
(`grep -c '^ *forbidden ' spec.fsl`). Without one the suite cannot find a
missing guard, however long its walk is; treat `fslc drive` as the main
evidence.

| Symptom | First suspect |
|---|---|
| "adapter not wired" | the binding edit is missing, or `reset` / `observe` raises |
| every test fails at the first comparison | `reset`, or the shape of `observe` |
| one field always differs | the projection of that field in `observe` |
| a state differs after a step that should have worked | the implementation refused the step; an ordinary scenario does not check the answer |
| a forbidden scenario fails | the implementation accepted it, or `step` does not return the rejection |
| the walk fails at step N | the implementation's behavior for that action in the state before it |

A failure is a difference between spec and implementation. Decide which one is
right from the requirement, and ask the user when it does not say. Do not edit
expected values in the generated file, delete a scenario, or loosen the adapter
to get a pass.

If the implementation goes past a limit that only keeps the model finite, that
is a known difference, not a defect. Report it, with the case that shows it. Do
not refuse the step or cap the value in the adapter to hide it.

### 5. Drive the same adapter

```sh
fslc drive spec.fsl --adapter-cmd python3 tests/wire_host.py   # pytest
fslc drive spec.fsl --adapter-cmd node tests/wire_host.mjs     # vitest
fslc drive spec.fsl --adapter-cmd dart test/wire_host.dart     # dart
fslc drive spec.fsl --adapter-cmd php tests/wire_host.php      # phpunit
fslc drive spec.fsl --adapter-cmd java -cp CLASSPATH FslWireHost            # kotlin
swift build --build-tests &&
  fslc drive spec.fsl --adapter-cmd sh Tests/APPTests/wire_host.sh          # swift
```

`--adapter-cmd` takes the rest of the line, so put it last. If the result is
`adapter_unavailable`, read the message: `python3` must be the interpreter that
has pytest, because the host imports the suite, and the project root is not on
the import path, so a project that is not installed needs `PYTHONPATH=.` in front
of `fslc`. The hosts use the binding you made in the suite; do not edit them. The
Vitest host reads the project's `vitest.config` or `vite.config`, but not
`setupFiles` or `environment`. For Kotlin, `CLASSPATH` is the runtime class path of the compiled tests. For
Swift, build again after every change, and exclude `wire_host.sh` from the test
target in `Package.swift`. If your `fsl-testgen` refuses `--wire-host` for your
target, it is an older version (0.2.1 has it only for `pytest` and `vitest`).
Update it, or write a small process adapter around the same class
([references/adapters.md](references/adapters.md#a-process-adapter)).
`fslc drive` refuses a `compose` spec: drive its components. A request may take
10 seconds; raise `--adapter-timeout` for a slow implementation.

**Choose `--depth`.** It is how many steps a planned case may take before the
step it tests, 4 by default. A guard that matters only later is not tested, and
the result is still `conformant`. Example: "no login after 5 wrong passwords"
first refuses after 5 steps, so depth 4 misses an implementation that never
locks and `--depth 5` finds it. For every guard, count the steps to the first
state where that guard alone refuses, not counting the refused step, and use the
largest number. If that is too slow, say which guards were not reached.

| Result | Meaning |
|---|---|
| `conformant` (exit 0) | every **planned** case up to `--depth` agreed; see `uncovered` below |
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

One defect often fails many cases. Group them before reading:

```sh
fslc drive spec.fsl --adapter-cmd … | python3 -c 'import collections,json,sys; d=json.load(sys.stdin); print(d["result"], d.get("cases_run"), collections.Counter((f["kind"], f.get("action")) for f in d.get("failures", [])))'
```

A failure names its case but not the steps before it. They are in the `setup` of
the case with the same name in `fslc testplan spec.fsl --depth N`.

`selection_coverage.uncovered` lists the transitions within the depth that the
plan did not pick. **A difference can hide there**, and a larger `--depth` does
not empty the list; it usually grows. On a small spec, always run every
transition as well
([references/adapters.md](references/adapters.md#every-transition)). Otherwise
report the number as not checked.

### 6. Show that the tests can fail

Copy the project to a scratch directory, break the implementation there in one
place, run everything again (the suite, `fslc drive`, and every transition if
you used it), and compare with the run before. If there were failures
before, fix them in the copy first, so that the run starts from `conformant`;
otherwise a guard that is already broken looks as if removing it changed
nothing.

- Skip one update, then drop one guard, then drop the guard that takes the most
  steps to reach. The last one shows whether `--depth` is large enough.
- A dropped guard may pass the generated suite; it must show in `fslc drive`.
- If you cannot change the implementation (a binary, someone else's service), put
  a wrapper in front of it that alters one answer.

If nothing fails, the adapter is not exercising the code or the depth is too
small. Delete the copy.

### 7. Regenerate when the spec changes

A suite is a snapshot: it does not notice that the spec moved on. Run step 1
again, redo the binding edit, and regenerate the wire host with the suite. If
the edit is forgotten every test fails as unwired, so nothing passes silently.
In CI, run `fslc drive`, which always reads the current spec, or compare the
`Source digest` in the header of a `pytest` suite with the spec's SHA-256. A
plain diff against a fresh suite always differs by the binding edit.

## Report

- Say which spec, layer, `fslc` version and target you used, the number of
  tests, the result and `--depth` of `fslc drive`, and what step 6 broke.
- For each difference give the shortest sequence of steps that shows it, and say
  whether you think the spec or the implementation is wrong.
- If only `fslc drive` finds a difference, say so. Suggest running it in CI, or
  adding a `forbidden` scenario to the spec; ask before changing the spec. Only
  a `requirements` document can declare one:
  `forbidden FB-1 "No cancel after shipping" { pay(0) ship(0) cancel(0) expect rejected }`.
- List the state fields and actions that are not connected to real code.
- Say what was not checked. The runs are finite and step one action at a time:
  they do not prove the implementation, do not check liveness (`leadsTo`), and
  do not cover concurrency or a crash inside one action.

## Another framework

A target that is not built in is an executable, not a change to `fsl-testgen`.
Follow [docs/PLUGIN.md](https://github.com/ymm-oss/fsl-testgen/blob/main/docs/PLUGIN.md)
and check it with `fsl-testgen plugin-check COMMAND`. The suite it generates
must fail while its adapter is not wired.
