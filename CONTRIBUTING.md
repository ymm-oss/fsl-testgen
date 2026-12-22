# Contributing

Everything in this repository is public and written in English.

## Layout

- `crates/fsl-testgen-core` — reads `testgen-input.v1` (`TestgenInput`, with
  every cross-check), the literal and identifier helpers targets print with
  (`render`), the `Target` trait (a checked document and options in, generated
  files out), the plugin protocol's request and response (`plugin`), and the
  writer every generated file goes through (`output`). Reading and generating
  do not touch the file system; only `output` does.
- `crates/fsl-testgen` — the command line, the built-in targets
  (`src/targets/`, each an implementation of `Target`), the host that finds and
  runs external targets (`plugin_host`) and `plugin-check` (`plugin_check`).
- `examples/unittest-plugin/` — an external target, used by the tests.
- `docs/` — [PLUGIN.md](docs/PLUGIN.md) (the plugin protocol),
  [PYTEST.md](docs/PYTEST.md) (how the pytest suite differs from fslc's),
  [WIRE-HOST.md](docs/WIRE-HOST.md) (the host that puts a suite's adapter on
  `adapter-wire.v1`).
- `skills/fsl-testgen/` — the agent skill, shipped with each release. Update it
  when the command line, the adapter interface or the wire host changes.
- `site/` — the published guide, plain HTML in English and Japanese. Edit both
  languages; `scripts/check_site.py` compares them.
- `examples/stamps/`, `examples/stamps-python/` — the projects the guide shows.
  `examples/stamps/src/cards.ts` has a defect on purpose. When a file changes,
  copy it into the pages; `scripts/check_site.py` follows the tutorial and
  compares every result the pages state.
- `schemas/` — the vendored contract schemas ([schemas/README.md](schemas/README.md)).
- `tests/golden/` — checked-in inputs and expected outputs.
- `scripts/` — the golden generator, the comparison with `fslc` and the check of
  the site. `npm_package.sh` packs the release files for `npx`, with `npm/`, and
  `check_npx.sh` runs the result.

## Checks

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

The tests of the Vitest wire host are ignored by default. They need Node.js and
the Vitest pinned in `crates/fsl-testgen/tests/wire_host/package-lock.json`:

```sh
npm ci --ignore-scripts --prefix crates/fsl-testgen/tests/wire_host
cargo test --locked --test wire_host -- --ignored vitest_host vitest_adapter
```

CI runs them too. It also downloads the published `fslc` named in
`.github/workflows/ci.yml` (`FSLC_VERSION`) and checks this repository against
it: the schema copies are that release's, `fslc drive` and the skill's
`every_transition.py` run through the wire hosts, and
`scripts/compare_with_fslc.py` finds no difference. When FSL releases a new
version, change `FSLC_VERSION`, `FSLC_SHA256` and `FSL_COMMIT` together.

## A new target: built in, or a plugin?

A target for a framework this repository does not cover does not have to be
built in. An external executable ([docs/PLUGIN.md](docs/PLUGIN.md)) gets the
same checked document and can live in any repository, in any language. Build a
target in when it should ship with `fsl-testgen` and be held to its goldens.

## Adding a built-in target

1. Add `crates/fsl-testgen/src/targets/<name>.rs` with a unit struct that
   implements `fsl_testgen_core::Target`. Read the document only through
   `TestgenInput`; print states, parameters and scenarios in the order given.
   Escape every string that comes from the document for the position it is
   printed in (`TestgenInput::source_name()` is already escaped for comment and
   string positions of the existing targets; scenario and action names are not
   escaped for you).
2. Decide what the suite does while its adapter is not wired. The default
   (`UnwiredAdapter::Fail`) must make every generated test fail; `Skip` may skip,
   or the target refuses it with an error when the framework cannot skip at run
   time. A test that passes without calling the implementation is the one
   outcome that is not allowed.
3. Register it in `builtin_targets()` in `src/targets/mod.rs`, add it to
   `TARGETS` in `crates/fsl-testgen/tests/support/mod.rs` and to the table in
   `README.md`. A built-in name can no longer be used by a plugin.
4. Add its expected outputs to the goldens (below) and extend
   `unwired_adapter_fails_by_default_and_skips_only_on_opt_in` in
   `src/targets/tests.rs` with the failing construct and the skipping one.

## Goldens

`tests/golden/<case>/` holds `input.json` (a `testgen-input.v1` document),
`case.json` (how it was produced) and one expected file per target:
`<target>` and `<target>.unwired` (`--allow-unwired`), or
`<target>.unwired.error` with the message when the target refuses.

The tests only read these files. They are written by

```sh
cargo build
scripts/regen_goldens.py --fslc PATH/TO/fslc --fsl-root PATH/TO/fsl-checkout \
    --fsl-testgen target/debug/fsl-testgen
```

which runs `fslc testgen-input` and `fslc testgen` of
[fsl-lang/fsl](https://gitlab.com/fsl-lang/fsl) for a fixed list of specs
(`CASES` in the script) and records their bytes.

There are two kinds of expected file, and they are evidence of different
things:

- **Frozen targets** (`vitest`, `swift`, `kotlin`, `dart`, `phpunit`): the
  bytes `fslc testgen` printed. `fslc` is the oracle; the test shows that this
  repository reproduces it. After regenerating, these files change only when
  `fslc` changed.
- **`pytest`**: the bytes this repository's own generator printed, because its
  suite differs from `fslc`'s on purpose ([docs/PYTEST.md](docs/PYTEST.md)).
  These files only detect a change you did not intend: review their diff by
  reading it. That the generated suite works is shown by
  `crates/fsl-testgen/tests/pytest_run.rs`, which runs it with pytest against
  the implementations in `crates/fsl-testgen/tests/pytest_run/`. The tests need
  `python3 -m pytest` (or `FSL_TESTGEN_PYTHON` pointing at an interpreter that
  has pytest) and fail without it.

`scripts/compare_with_fslc.py` runs the same comparison over every spec of an
fsl checkout without writing anything.

The golden inputs are also compiled into the binary: `plugin-check` runs a
plugin over them. A new case is picked up by `plugin-check` when it is added to
`INPUTS` in `crates/fsl-testgen/src/plugin_check.rs`.

## Changing the plugin protocol

The protocol is `docs/PLUGIN.md`, the two schemas `schemas/plugin-*.v1.schema.json`
and `crates/fsl-testgen-core/src/plugin.rs`; `tests/plugin.rs` holds them
together (the reader and the response schema must agree on a list of samples,
and every request must validate against the request schema). Plugins live in
other repositories, so a change an existing plugin cannot ignore needs a new
`protocol` number, not an edit of protocol 1.

## Releasing

1. In a pull request, set `version` in `Cargo.toml` (and `Cargo.lock`) and in
   the download URLs of `README.md`, the skill and `site/`
   (`scripts/check_site.py` lists the old ones), and write
   `docs/release-notes/vX.Y.Z.md`, the body of the release.
2. After the merge, run the `Release` workflow by hand on `main`
   (`gh workflow run release.yml`). It builds and tests every platform and
   publishes nothing.
3. Tag that commit `vX.Y.Z` and push the tag. The workflow runs again and, when
   every platform passed, publishes the release with its files.

Never move or reuse a pushed tag; fix the problem and release the next version.
If publishing failed and left a draft, delete the draft before running the
failed job again.
