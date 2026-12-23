# Adapters for the wire hosts

`tests/wire_host.rs` runs the generated suites and their wire hosts against
these files.

| File | What |
|---|---|
| `counter.input.json` | `fslc testgen-input counter.fsl`, run in `rust/fslc/tests/fixtures/drive/` of fsl-lang/fsl (the spec of the reference adapter of `fslc drive`) |
| `counter.py` | that spec's five variants (one correct, four broken) as in-language `Adapter` classes, the same implementation as fsl's `counter_adapter.py` there |
| `loose.py` | an `Adapter` that answers as loosely as the in-language contract allows, one answer per action name |
| `counter.ts`, `loose.ts` | the same two for the Vitest suite |
| `package.json`, `package-lock.json` | the Vitest that runs it; `npm ci --ignore-scripts` here installs it |
| `dart/`, `kotlin/`, `php/`, `swift/` | the same two for the other suites, an implementation of `shapes.fsl`, and what a project of that language needs; `FSL_FIXTURE` chooses the adapter |
| `shapes.fsl` | a spec whose state has a field of every kind of type |
| `languages.rs` | the tests of those four |
| `nested_option.py` | an implementation of fsl's `rust/fslc/tests/fixtures/nested_option_replay.fsl`, whose state is an `Option` in an `Option`, and one that drops the inner tag |

The ignored tests of `tests/wire_host.rs` (`FSLC` and `FSL_ROOT` set) also run
the skill's `every_transition.py` with these adapters, and check that
`counter.input.json` is still what `fslc testgen-input` prints for that spec,
apart from `fslc_version`.

## Running the ignored tests

Set `FSLC` to an `fslc` and `FSL_ROOT` to a checkout of fsl-lang/fsl of the same
version, then run one language, or all of them without a filter:

| Language | Install | Filter |
|---|---|---|
| Node.js | `npm ci --ignore-scripts` | `vitest` |
| Dart | `dart pub get` in `dart/` | `languages::dart` |
| PHP 8.3 | `composer install` in `php/` | `languages::phpunit` |
| Kotlin | a Kotlin compiler and a JDK; `KOTLIN_HOME`: the directory that has `bin/kotlinc`; `JUNIT_CONSOLE`: `junit-platform-console-standalone` as a jar | `languages::kotlin` |
| Swift | Swift 6 | `languages::swift` |

```sh
FSLC=path/to/fslc FSL_ROOT=path/to/fsl cargo test --test wire_host -- --ignored languages::dart
```
