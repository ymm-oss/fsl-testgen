# Schemas

## Copied from fsl-lang/fsl

`testgen-input.v1.schema.json` is the contract this repository reads. It
refers to three other schemas by `$id`, so they are vendored with it:

| File | `$id` |
|---|---|
| `testgen-input.v1.schema.json` | `https://fsl.dev/schemas/fslc/kernel/testgen-input.v1.schema.json` |
| `testgen-trace.v1.schema.json` | `https://fsl.dev/schemas/fslc/kernel/testgen-trace.v1.schema.json` |
| `test-plan.v1.schema.json` | `https://fsl.dev/schemas/fslc/kernel/test-plan.v1.schema.json` |
| `kernel.v1.schema.json` | `https://fsl.dev/schemas/fslc/kernel/kernel.v1.schema.json` |

They are byte-for-byte copies of `schemas/fslc/kernel/` in
[fsl-lang/fsl](https://gitlab.com/fsl-lang/fsl) at commit
[`bf9c34e64e3dbcea2edd05cf735aef335b16a6ee`](https://gitlab.com/fsl-lang/fsl/-/commit/bf9c34e64e3dbcea2edd05cf735aef335b16a6ee),
which GitLab merge request
[fsl-lang/fsl!22](https://gitlab.com/fsl-lang/fsl/-/merge_requests/22) merged into
`main`. Each file has had its bytes since the commit that last changed it:

| File | Last changed in | What that change was |
|---|---|---|
| `testgen-input.v1.schema.json` | [`bf9c34e6`](https://gitlab.com/fsl-lang/fsl/-/commit/bf9c34e64e3dbcea2edd05cf735aef335b16a6ee), merged by [fsl-lang/fsl!22](https://gitlab.com/fsl-lang/fsl/-/merge_requests/22) | the `spec` pattern (GitHub ymm-oss/fsl#2091); before it, [fsl-lang/fsl!17](https://gitlab.com/fsl-lang/fsl/-/merge_requests/17) (ymm-oss/fsl#2093) pinned the embedded `test_plan` to 1.0.0 |
| `test-plan.v1.schema.json` | [`f9bf9b55`](https://gitlab.com/fsl-lang/fsl/-/commit/f9bf9b55e7e8f3b3dc8361de1b86455f6cf5ca68), merged by [fsl-lang/fsl!21](https://gitlab.com/fsl-lang/fsl/-/merge_requests/21) | the review of 1.2.0, a code-audit slice that fell back (ymm-oss/fsl#2096), which requires its `focus.requirements` to be empty; before it, [fsl-lang/fsl!17](https://gitlab.com/fsl-lang/fsl/-/merge_requests/17) added 1.1.0, the focused plan (ymm-oss/fsl#2093) |
| `testgen-trace.v1.schema.json` | [`23a1bee9`](https://gitlab.com/fsl-lang/fsl/-/commit/23a1bee958c9f5815a105a8210c1fea59f4e27b9) | ymm-oss/fsl#297 on GitHub, before FSL moved to GitLab |
| `kernel.v1.schema.json` | [`fda5cfbf`](https://gitlab.com/fsl-lang/fsl/-/commit/fda5cfbf49cc2e11a4f8068d489e6bd162f7085e) | ymm-oss/fsl#216 on GitHub, before FSL moved to GitLab |

Do not edit them here; copy them again when the contract gets a new minor
version.

`test-plan.v1` lists 1.0.0, 1.1.0 and 1.2.0, but `testgen-input.v1` embeds
only a 1.0.0 plan, and that is the only version the reader in
`fsl-testgen-core` accepts.

`adapter-wire.v1.schema.json`
(`https://fsl.dev/schemas/fslc/adapter/adapter-wire.v1.schema.json`) is the
line protocol between `fslc drive` and a process adapter, which the wire host
speaks ([docs/WIRE-HOST.md](../docs/WIRE-HOST.md)). It is a byte-for-byte copy
of `schemas/fslc/adapter/adapter-wire.v1.schema.json` in
[fsl-lang/fsl](https://gitlab.com/fsl-lang/fsl) at commit
[`943c91b8a3f16220fe1c6ef837679b80ef2311f8`](https://gitlab.com/fsl-lang/fsl/-/commit/943c91b8a3f16220fe1c6ef837679b80ef2311f8),
the last change to that file, which GitLab merge request
[fsl-lang/fsl!18](https://gitlab.com/fsl-lang/fsl/-/merge_requests/18) (GitHub ymm-oss/fsl#2094)
merged into `main`. `fsl-testgen` does not read
the schema at run time; `crates/fsl-testgen/tests/wire_host.rs` checks every
response of the generated host against it and, given an fsl checkout, that
the copy is still fsl's.

The tests validate every golden input against `testgen-input.v1.schema.json`.
`fsl-testgen` itself does not load the schemas at run time: it reads a document
through the cross-checks in `fsl-testgen-core`, which are stricter than the
schema (they also compare names across `state`, `actions`, `scenarios`, `walk`
and `kernel`).

## Defined here

| File | What |
|---|---|
| `plugin-request.v1.schema.json` | what an external target executable reads on standard input |
| `plugin-response.v1.schema.json` | what it writes on standard output |

They are plugin protocol 1, described in [docs/PLUGIN.md](../docs/PLUGIN.md).
The tests validate every request `fsl-testgen` sends against the request
schema, and check that the response schema and the reader in
`fsl-testgen-core` accept and reject the same samples.
