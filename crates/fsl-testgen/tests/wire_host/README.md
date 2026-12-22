# The counter, for the wire hosts

`tests/wire_host.rs` runs the generated suites and their `wire_host.py` and
`wire_host.mjs` against these files.

| File | What |
|---|---|
| `counter.input.json` | `fslc testgen-input counter.fsl`, run in `rust/fslc/tests/fixtures/drive/` of fsl-lang/fsl (the spec of the reference adapter of `fslc drive`) |
| `counter.py` | that spec's five variants (one correct, four broken) as in-language `Adapter` classes, the same implementation as fsl's `counter_adapter.py` there |
| `loose.py` | an `Adapter` that answers as loosely as the in-language contract allows, one answer per action name |
| `counter.ts`, `loose.ts` | the same two for the Vitest suite |
| `package.json`, `package-lock.json` | the Vitest that runs it; `npm ci --ignore-scripts` here installs it |
| `nested_option.py` | an implementation of fsl's `rust/fslc/tests/fixtures/nested_option_replay.fsl`, whose state is an `Option` in an `Option`, and one that drops the inner tag |

The ignored tests of `tests/wire_host.rs` (`FSLC` and `FSL_ROOT` set) also run
the skill's `every_transition.py` with these adapters, and check that
`counter.input.json` is still what `fslc testgen-input` prints for that spec,
apart from `fslc_version`.
