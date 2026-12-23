// SPDX-License-Identifier: Apache-2.0

//! The wire hosts (`generate --wire-host`).
//!
//! A host puts the generated suite's adapter on `adapter-wire.v1`
//! (`schemas/adapter-wire.v1.schema.json`, copied from fsl-lang/fsl). These
//! tests run the generated `wire_host.py` with Python and `wire_host.mjs`
//! with Node.js and check every response against the definition its request
//! calls for, and what the host makes of each answer the in-language contract
//! allows.
//!
//! The hosts of the other targets are in `wire_host/languages.rs`.
//!
//! The tests of `wire_host.mjs` are ignored by default, because they need
//! Node.js and the Vitest of `tests/wire_host/package.json`:
//! `npm ci --prefix crates/fsl-testgen/tests/wire_host`.
//!
//! The other ignored tests need fsl-lang/fsl, too:
//! `FSLC=path/to/fslc FSL_ROOT=path/to/fsl cargo test --test wire_host --
//! --ignored`. One checks the skill's `every_transition.py`. The others
//! run `fslc drive` through each host and show that the class that passes the generated suite also
//! passes `fslc drive` through the host, and that for the broken variants of
//! fsl's reference adapter the host route and the direct process adapter give
//! the same `drive.v1` document.

mod support;

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};
use support::{
    TARGETS, cases, failure, pytest, python, repository_root, run, scratch, unwired_modes,
};

#[path = "wire_host/languages.rs"]
mod languages;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/wire_host")
        .join(name)
}

fn counter_input() -> String {
    std::fs::read_to_string(fixture("counter.input.json")).expect("read counter.input.json")
}

/// Generate the pytest suite and its host for `input` into a new directory.
fn generate(input: &str, flags: &[&str]) -> PathBuf {
    generate_for("pytest", input, flags)
}

fn generate_for(target: &str, input: &str, flags: &[&str]) -> PathBuf {
    let directory = scratch("wire-host");
    let out = directory.to_str().expect("UTF-8 path");
    let mut args = vec![
        "generate",
        "--target",
        target,
        "--wire-host",
        "--out-dir",
        out,
    ];
    args.extend(flags);
    let done = run(&args, input);
    assert_eq!(
        done.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    directory
}

/// Copy `module.py` of `tests/wire_host` (or `../pytest_run/module.py`) next
/// to the suite and bind `Adapter` to its `class`, as a user does by editing
/// the class.
fn bind(directory: &Path, module: &str, class: &str) {
    let source = fixture(&format!("{module}.py"));
    let module = module.rsplit('/').next().expect("module name");
    std::fs::copy(source, directory.join(format!("{module}.py"))).expect("copy the adapter");
    let suite = directory.join("test_conformance.py");
    let mut text = std::fs::read_to_string(&suite).expect("read the suite");
    text.push_str(&format!("\n\nfrom {module} import {class} as Adapter\n"));
    std::fs::write(&suite, text).expect("write the suite");
}

/// Generate the Vitest suite of the counter with its host, next to the
/// installed Vitest.
fn generate_vitest(flags: &[&str]) -> PathBuf {
    let modules = fixture("node_modules");
    assert!(
        modules.join("vitest").exists(),
        "vitest is required to run this test: npm ci --prefix crates/fsl-testgen/tests/wire_host"
    );
    let directory = generate_for("vitest", &counter_input(), flags);
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink(modules, directory.join("node_modules"));
    #[cfg(windows)]
    let linked = std::os::windows::fs::symlink_dir(modules, directory.join("node_modules"));
    linked.expect("link node_modules");
    directory
}

/// Copy `module.ts` of `tests/wire_host` next to the suite, import `class`
/// from `specifier` and let `makeAdapter()` return a new one: the edit a user
/// makes in the suite. The host is not edited.
fn bind_vitest(directory: &Path, module: &str, class: &str, specifier: &str) {
    let file = format!("{module}.ts");
    std::fs::copy(fixture(&file), directory.join(&file)).expect("copy the adapter");
    let suite = directory.join("conformance.test.ts");
    let mut text = std::fs::read_to_string(&suite).expect("read the suite");
    for (line, edited) in [
        (
            "import { test, expect } from \"vitest\";\n",
            format!(
                "import {{ test, expect }} from \"vitest\";\nimport {{ {class} }} from \"{specifier}\";\n"
            ),
        ),
        (
            "  throw new Error(\"wire your implementation: implement makeAdapter()\");\n",
            format!("  return new {class}();\n"),
        ),
    ] {
        assert_eq!(text.matches(line).count(), 1, "{line}");
        text = text.replace(line, &edited);
    }
    std::fs::write(&suite, text).expect("write the suite");
}

/// The counter's pytest suite, wired to the correct class.
fn pytest_counter() -> PathBuf {
    let directory = generate(&counter_input(), &[]);
    bind(&directory, "counter", "Correct");
    directory
}

/// The counter's Vitest suite, wired to `class` of `module`.
fn vitest_counter(module: &str, class: &str) -> PathBuf {
    let directory = generate_vitest(&[]);
    bind_vitest(&directory, module, class, &format!("./{module}"));
    directory
}

/// A file next to a project whose host is started in a way of its own: the
/// command as a JSON array.
const HOST_COMMAND: &str = "host-command.json";

/// How the host in `directory` is started.
fn host_command(directory: &Path) -> Vec<String> {
    if let Ok(text) = std::fs::read_to_string(directory.join(HOST_COMMAND)) {
        serde_json::from_str(&text).expect("a JSON array of strings")
    } else if directory.join("wire_host.mjs").exists() {
        vec!["node".to_owned(), "wire_host.mjs".to_owned()]
    } else {
        vec![python(), "wire_host.py".to_owned()]
    }
}

/// Run the host in `directory` with `requests`, one per line.
fn host(directory: &Path, requests: &[Value]) -> Output {
    let command = host_command(directory);
    let text = requests
        .iter()
        .map(|request| format!("{request}\n"))
        .collect::<String>();
    feed(
        Command::new(&command[0])
            .args(&command[1..])
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .current_dir(directory),
        text.into_bytes(),
    )
}

/// Run `command` with `input` on its stdin.
fn feed(command: &mut Command, input: Vec<u8>) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|error| panic!("cannot run {command:?}: {error}"));
    let mut pipe = child.stdin.take().expect("stdin");
    let writer = std::thread::spawn(move || {
        let _ = pipe.write_all(&input);
    });
    let output = child.wait_with_output().expect("wait for the process");
    writer.join().expect("stdin writer");
    output
}

fn schema() -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(repository_root().join("schemas/adapter-wire.v1.schema.json"))
            .expect("read adapter-wire.v1.schema.json"),
    )
    .expect("adapter-wire.v1.schema.json is JSON")
}

/// A validator for one definition of `adapter-wire.v1`.
fn definition(name: &str) -> jsonschema::Validator {
    let mut root = schema();
    let object = root.as_object_mut().expect("schema object");
    object.remove("oneOf");
    object.insert("$ref".to_owned(), json!(format!("#/$defs/{name}")));
    jsonschema::validator_for(&root).expect("adapter-wire.v1 compiles")
}

/// A session of the host: each request, and the response it got. Every
/// response is one JSON line, valid under the `reply_to_*` definition of its
/// request; `bye` gets none and the host exits 0.
fn session(directory: &Path, requests: &[Value]) -> Vec<Value> {
    let output = host(directory, requests);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    let stdout = String::from_utf8(output.stdout).expect("the wire is UTF-8");
    let answered = requests
        .iter()
        .filter(|request| request["type"] != "bye")
        .collect::<Vec<_>>();
    let lines = stdout.lines().collect::<Vec<_>>();
    assert_eq!(lines.len(), answered.len(), "{stdout}\n{stderr}");
    lines
        .into_iter()
        .zip(answered)
        .map(|(line, request)| {
            assert!(
                line.is_ascii() && !line.trim().is_empty(),
                "a line of one JSON object: {line:?}"
            );
            let response: Value = serde_json::from_str(line).expect("a JSON line");
            let reply = format!("reply_to_{}", request["type"].as_str().expect("type"));
            let errors = definition(&reply)
                .iter_errors(&response)
                .map(|error| error.to_string())
                .collect::<Vec<_>>();
            assert!(errors.is_empty(), "{response} for {request}: {errors:?}");
            response
        })
        .collect()
}

fn hello_request() -> Value {
    json!({
        "type": "hello",
        "protocol": "adapter-wire.v1",
        "schema_version": "1.0.0",
        "spec": "Counter",
        "state": ["count", "mode"],
        "actions": [
            {"name": "add", "params": ["n"]},
            {"name": "close", "params": []},
            {"name": "reopen", "params": []}
        ]
    })
}

fn hello_response() -> Value {
    json!({"type": "hello", "protocol": "adapter-wire.v1", "schema_version": "1.0.0"})
}

fn step(action: &str, params: Value) -> Value {
    json!({"type": "step", "action": action, "params": params})
}

fn bare(kind: &str) -> Value {
    json!({ "type": kind })
}

fn error_message(response: &Value) -> &str {
    response["error"]["message"]
        .as_str()
        .unwrap_or_else(|| panic!("an error response: {response}"))
}

// ---- Generation ---------------------------------------------------------------

/// The host is a second file. The suite next to it is byte for byte the one
/// generated without `--wire-host`, for every golden input and both unwired
/// modes, and the host is the same for the same document.
#[test]
fn the_host_is_a_second_file_and_leaves_the_suite_alone() {
    for case in cases() {
        for (target, hosts) in [
            ("pytest", &["wire_host.py"][..]),
            ("vitest", &["wire_host.mjs"]),
            ("swift", &["WireHost.swift", "wire_host.sh"]),
            ("kotlin", &["WireHost.kt"]),
            ("dart", &["wire_host.dart"]),
            ("phpunit", &["wire_host.php"]),
        ] {
            assert!(TARGETS.contains(&target));
            for (suffix, flags) in unwired_modes() {
                if target == "kotlin" && !flags.is_empty() {
                    continue; // refused, with or without a host
                }
                let directory = generate_for(target, &case.input, flags);
                let files = |directory: &Path| {
                    std::fs::read_dir(directory)
                        .expect("read the output")
                        .map(|entry| {
                            let path = entry.expect("entry").path();
                            let name = path.file_name().expect("name").to_owned();
                            (
                                name.into_string().expect("UTF-8"),
                                std::fs::read(path).expect("read a file"),
                            )
                        })
                        .collect::<std::collections::BTreeMap<_, _>>()
                };
                let mut written = files(&directory);
                assert_eq!(
                    written,
                    files(&generate_for(target, &case.input, flags)),
                    "{} {target}: the host is not deterministic",
                    case.name
                );
                for host in hosts {
                    assert!(written.remove(*host).is_some(), "{} {host}", case.name);
                }
                assert_eq!(
                    written.into_values().map(Ok).collect::<Vec<_>>(),
                    [case.expected(&format!("{target}{suffix}"))],
                    "{} {target}{suffix}: the suite changed",
                    case.name
                );
            }
        }
        // The host is Python whatever the spec and file names are.
        parses(
            Command::new(python()).args([
                "-c",
                "import ast, sys; ast.parse(open(sys.argv[1], encoding='utf-8').read())",
            ]),
            &generate(&case.input, &[]).join("wire_host.py"),
        );
    }
}

fn parses(parser: &mut Command, host: &Path) {
    let parsed = parser.arg(host).output().expect("run the parser");
    assert!(
        parsed.status.success(),
        "{}: {}",
        host.display(),
        String::from_utf8_lossy(&parsed.stderr)
    );
}

#[test]
fn the_host_needs_out_dir() {
    let input = counter_input();
    for flags in [&["--wire-host"][..], &["--wire-host", "-o", "suite.py"][..]] {
        let mut args = vec!["generate", "--target", "pytest"];
        args.extend(flags);
        assert_eq!(
            failure(&run(&args, &input)),
            (
                2,
                "usage".to_owned(),
                "--wire-host writes the host as a second file: use --out-dir DIR".to_owned()
            )
        );
    }
}

// ---- The session --------------------------------------------------------------

/// The counter's correct class behind the host: a hello, a case with an
/// accepted step (which returns nothing in the language), two rejections, and
/// a second case on the same process.
#[test]
fn the_host_answers_a_session() {
    answers_a_session(&pytest_counter());
}

fn answers_a_session(directory: &Path) {
    let responses = session(
        directory,
        &[
            hello_request(),
            bare("reset"),
            bare("observe"),
            step("add", json!({"n": 2})),
            bare("observe"),
            step("add", json!({"n": 2})),
            bare("observe"),
            step("reopen", json!({})),
            bare("reset"),
            bare("observe"),
            bare("bye"),
        ],
    );
    assert_eq!(
        responses,
        [
            hello_response(),
            json!({"ok": true}),
            json!({"state": {"count": 0, "mode": "Open"}}),
            json!({"ok": true}),
            json!({"state": {"count": 2, "mode": "Open"}}),
            json!({"ok": false, "kind": "requires_failed"}),
            json!({"state": {"count": 2, "mode": "Open"}}),
            json!({"ok": false}),
            json!({"ok": true}),
            json!({"state": {"count": 0, "mode": "Open"}}),
        ]
    );
}

/// What the host makes of every answer the in-language contract allows
/// (DESIGN-adapter-wire.md, "What path G does differently"): nothing that is
/// not a rejection becomes `{"ok":true}`, a kind outside the wire's six is
/// dropped, an exception is an `error`, and an observation is sent as it is
/// or refused, never completed.
#[test]
fn the_host_completes_what_the_language_contract_leaves_open() {
    let directory = generate(&counter_input(), &[]);
    bind(&directory, "loose", "Loose");
    let kinds = schema()["$defs"]["rejection_kind"]["enum"]
        .as_array()
        .expect("rejection_kind enum")
        .clone();
    assert_eq!(kinds.len(), 6);
    let mut requests = vec![hello_request(), bare("reset")];
    let mut expected = vec![hello_response(), json!({"ok": true})];
    for (action, response) in [
        ("returns_none", json!({"ok": true})),
        ("returns_true", json!({"ok": true})),
        ("ok_with_extra", json!({"ok": true})),
        ("no_ok", json!({"ok": true})),
        ("ok_is_zero", json!({"ok": true})),
        ("reject_without_kind", json!({"ok": false})),
    ] {
        requests.push(step(action, json!({})));
        expected.push(response);
    }
    // Every kind of the schema passes; `bad_call` (path G only), an unknown
    // string, a non-string and a missing kind are dropped.
    for kind in &kinds {
        requests.push(step("reject", json!({ "kind": kind })));
        expected.push(json!({"ok": false, "kind": kind}));
    }
    for kind in [
        json!("bad_call"),
        json!("guard"),
        json!(["requires_failed"]),
        Value::Null,
    ] {
        requests.push(step("reject", json!({ "kind": kind })));
        expected.push(json!({"ok": false}));
    }
    // Sent as observed: a missing or an extra field is drive's
    // protocol_violation, not the host's to fix.
    for (shape, state) in [
        ("missing", json!({"count": 0})),
        ("extra", json!({"count": 0, "mode": "Open", "at": "noon"})),
        (
            "nested",
            json!({"count": [{"a": [1, null]}], "mode": "Open"}),
        ),
    ] {
        requests.extend([step("observe", json!({ "as": shape })), bare("observe")]);
        expected.extend([json!({"ok": true}), json!({ "state": state })]);
    }
    // What the adapter writes to stdout below Python (a raw write to file
    // descriptor 1, a child process) reaches stderr, not the wire: `session`
    // finds one valid response per request and nothing else.
    for action in ["write_fd_1", "child_process"] {
        requests.push(step(action, json!({})));
        expected.push(json!({"ok": true}));
    }
    // Every reset starts from a new Adapter, as every generated test does.
    requests.extend([
        bare("reset"),
        step("count_instances", json!({})),
        bare("observe"),
    ]);
    expected.extend([
        json!({"ok": true}),
        json!({"ok": true}),
        json!({"state": {"count": 2, "mode": "Open"}}),
    ]);
    let responses = session(&directory, &requests);
    assert_eq!(responses, expected);

    // Errors, each with its reason.
    let mut requests = vec![hello_request(), bare("reset")];
    let mut reasons = vec![];
    requests.push(step("raise", json!({})));
    reasons.push("KeyError: 'B'".to_owned());
    requests.push(step("not_wired", json!({})));
    reasons
        .push("adapter not wired: NotImplementedError: wire your implementation step".to_owned());
    for (shape, reason) in [
        ("list", "observe() returned a list, not a dict"),
        (
            "int_key",
            "observe(): the key 0 in state.count is not a string; the wire writes a Map key as a string ('0', 'true', a member name)",
        ),
        (
            "nan",
            "the answer is not JSON: ValueError: Out of range float values are not JSON compliant",
        ),
        (
            "set",
            "the answer is not JSON: TypeError: Object of type set is not JSON serializable",
        ),
    ] {
        requests.extend([step("observe", json!({ "as": shape })), bare("observe")]);
        reasons.extend(["".to_owned(), reason.to_owned()]);
    }
    requests.push(bare("bye"));
    let responses = session(&directory, &requests);
    assert_eq!(responses[..2], [hello_response(), json!({"ok": true})]);
    for (response, reason) in responses[2..].iter().zip(&reasons) {
        if reason.is_empty() {
            assert_eq!(response, &json!({"ok": true}));
        } else {
            assert!(
                error_message(response).starts_with(reason.as_str()),
                "{response}: expected {reason}"
            );
        }
    }

    // What the adapter wrote to stdout (at import, in every step, through
    // file descriptor 1 and from a child process) reached stderr, and the
    // wire carries the responses alone.
    let output = host(
        &directory,
        &[
            hello_request(),
            bare("reset"),
            step("returns_none", json!({})),
            step("write_fd_1", json!({})),
            step("child_process", json!({})),
        ],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    for text in [
        "printed while the adapter is imported",
        "printed by step returns_none",
        "written to file descriptor 1",
        "printed by a child process",
    ] {
        assert!(stderr.contains(text), "{text}: {stderr}");
    }
    let stdout = String::from_utf8(output.stdout).expect("UTF-8");
    assert_eq!(
        stdout,
        "{\"type\": \"hello\", \"protocol\": \"adapter-wire.v1\", \"schema_version\": \"1.0.0\"}\n\
         {\"ok\": true}\n{\"ok\": true}\n{\"ok\": true}\n{\"ok\": true}\n"
    );
}

/// A reset that fails leaves no adapter behind: the steps and observations
/// that follow are refused until a reset succeeds, never answered by the
/// adapter of the case before.
#[test]
fn a_failed_reset_leaves_no_adapter() {
    let directory = generate(&counter_input(), &[]);
    bind(&directory, "loose", "Loose");
    let responses = session(
        &directory,
        &[
            hello_request(),
            bare("reset"),
            step("fail_next_reset", json!({})),
            bare("reset"),
            bare("observe"),
            step("returns_none", json!({})),
            bare("reset"),
            bare("observe"),
            bare("bye"),
        ],
    );
    assert_eq!(
        responses[..3],
        [hello_response(), json!({"ok": true}), json!({"ok": true})]
    );
    assert_eq!(error_message(&responses[3]), "RuntimeError: reset failed");
    assert_eq!(
        error_message(&responses[4]),
        "observe before a successful reset"
    );
    assert_eq!(
        error_message(&responses[5]),
        "step before a successful reset"
    );
    assert_eq!(
        responses[6..],
        [
            json!({"ok": true}),
            json!({"state": {"count": 0, "mode": "Open"}})
        ]
    );
}

/// Nothing but `hello` is answered before a successful `hello`, and a
/// refused `hello` leaves the session where it was before the first one.
#[test]
fn nothing_runs_before_a_successful_hello() {
    runs_nothing_before_hello(&pytest_counter());
}

fn runs_nothing_before_hello(directory: &Path) {
    let mut other_spec = hello_request();
    other_spec["spec"] = json!("Toggle");
    let responses = session(
        directory,
        &[
            bare("reset"),
            step("add", json!({"n": 1})),
            bare("observe"),
            hello_request(),
            bare("reset"),
            other_spec,
            bare("observe"),
            step("add", json!({"n": 1})),
            hello_request(),
            bare("reset"),
            bare("observe"),
        ],
    );
    for (index, kind) in [(0, "reset"), (1, "step"), (2, "observe")] {
        assert_eq!(
            error_message(&responses[index]),
            format!("{kind} before a successful hello")
        );
    }
    assert_eq!(responses[3..5], [hello_response(), json!({"ok": true})]);
    assert!(error_message(&responses[5]).starts_with("this host was generated for the spec"));
    assert_eq!(
        error_message(&responses[6]),
        "observe before a successful hello"
    );
    assert_eq!(
        error_message(&responses[7]),
        "step before a successful hello"
    );
    assert_eq!(
        responses[8..],
        [
            hello_response(),
            json!({"ok": true}),
            json!({"state": {"count": 0, "mode": "Open"}})
        ]
    );
}

/// The session ends at `bye`, and at the end of stdin, with status 0 and
/// nothing more on the wire.
#[test]
fn the_host_ends_at_bye_and_at_the_end_of_its_input() {
    ends_at_bye_and_at_the_end(&pytest_counter());
}

fn ends_at_bye_and_at_the_end(directory: &Path) {
    let output = host(
        directory,
        &[hello_request(), bare("bye"), bare("reset"), bare("observe")],
    );
    assert_eq!(output.status.code(), Some(0));
    let lines = |output: &Output| {
        String::from_utf8(output.stdout.clone())
            .expect("UTF-8")
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).expect("a JSON line"))
            .collect::<Vec<_>>()
    };
    assert_eq!(lines(&output), [hello_response()]);
    let output = host(directory, &[hello_request(), bare("reset")]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(lines(&output), [hello_response(), json!({"ok": true})]);
}

/// The host refuses a session it was not generated for, so that drive
/// reports `adapter_unavailable` instead of judging a stale suite.
#[test]
fn the_host_refuses_another_session() {
    refuses_another_session(&pytest_counter());
}

fn refuses_another_session(directory: &Path) {
    let mut other_version = hello_request();
    other_version["schema_version"] = json!("1.1.0");
    let mut other_protocol = hello_request();
    other_protocol["protocol"] = json!("adapter-wire.v2");
    let mut other_spec = hello_request();
    other_spec["spec"] = json!("Toggle");
    let mut other_state = hello_request();
    other_state["state"] = json!(["count", "mode", "limit"]);
    let mut other_params = hello_request();
    other_params["actions"][0]["params"] = json!(["n", "m"]);
    let mut fewer_actions = hello_request();
    fewer_actions["actions"]
        .as_array_mut()
        .expect("actions")
        .pop();
    let mut twice = hello_request();
    twice["actions"]
        .as_array_mut()
        .expect("actions")
        .push(json!({"name": "add", "params": ["n"]}));
    let mut reordered = hello_request();
    reordered["state"] = json!(["mode", "count"]);
    reordered["actions"]
        .as_array_mut()
        .expect("actions")
        .reverse();
    for (request, reason) in [
        (
            other_version,
            "this host speaks adapter-wire.v1 1.0.0 only, not adapter-wire.v1 1.1.0",
        ),
        (
            other_protocol,
            "this host speaks adapter-wire.v1 1.0.0 only, not adapter-wire.v2 1.0.0",
        ),
        (
            other_spec,
            "this host was generated for the spec Counter, not Toggle",
        ),
        (
            other_state,
            "the spec Counter has other state fields or actions",
        ),
        (
            other_params,
            "the spec Counter has other state fields or actions",
        ),
        (
            fewer_actions,
            "the spec Counter has other state fields or actions",
        ),
        (twice, "hello names an action twice"),
    ] {
        let responses = session(directory, &[request]);
        assert!(
            error_message(&responses[0]).starts_with(reason),
            "{}",
            responses[0]
        );
    }
    // The order of the names is not the host's concern.
    assert_eq!(session(directory, &[reordered]), [hello_response()]);
}

/// An unwired suite's host answers `hello`, then fails every case at
/// `reset` with the suite's own reason; a host without the suite fails
/// `hello`.
#[test]
fn an_unwired_or_missing_adapter_fails() {
    let directory = generate(&counter_input(), &[]);
    let responses = session(
        &directory,
        &[
            hello_request(),
            bare("reset"),
            bare("observe"),
            step("add", json!({"n": 1})),
        ],
    );
    assert_eq!(responses[0], hello_response());
    assert_eq!(
        error_message(&responses[1]),
        "adapter not wired: NotImplementedError: wire your implementation reset"
    );
    assert_eq!(
        error_message(&responses[2]),
        "observe before a successful reset"
    );
    assert_eq!(
        error_message(&responses[3]),
        "step before a successful reset"
    );

    std::fs::remove_file(directory.join("test_conformance.py")).expect("remove the suite");
    let responses = session(&directory, &[hello_request(), bare("reset")]);
    for response in &responses {
        assert!(
            error_message(response)
                .starts_with("cannot import Adapter from test_conformance.py: ModuleNotFoundError"),
            "{response}"
        );
    }
}

// ---- The counter through the suite and fslc drive -----------------------------

/// The variants of fsl's `counter_adapter.py`, and the class of
/// `tests/wire_host/counter.py` that implements each.
const VARIANTS: [(&str, &str); 5] = [
    ("correct", "Correct"),
    ("missing_guard", "MissingGuard"),
    ("missing_update", "MissingUpdate"),
    ("exception", "Raising"),
    ("out_of_range", "OutOfRange"),
];

/// The generated suite on the counter, per variant: the correct class passes
/// every test; what each broken one fails. (A missing guard on `close` passes
/// the suite: no scenario of the counter is forbidden, and the walk takes only
/// enabled steps. `fslc drive` catches it; see the next test.)
#[test]
fn the_counter_suite_passes_the_correct_class() {
    for (variant, class, failed) in [
        ("correct", "Correct", &[][..]),
        ("missing_guard", "MissingGuard", &[][..]),
        (
            "missing_update",
            "MissingUpdate",
            &["test_random_walk_conformance"][..],
        ),
        (
            "exception",
            "Raising",
            &["test_scenario_cover_reopen", "test_random_walk_conformance"][..],
        ),
        (
            "out_of_range",
            "OutOfRange",
            &["test_scenario_cover_reopen", "test_random_walk_conformance"][..],
        ),
    ] {
        assert!(VARIANTS.contains(&(variant, class)));
        let directory = generate(&counter_input(), &[]);
        bind(&directory, "counter", class);
        let run = pytest(&directory);
        let failed = failed.iter().map(|&name| name.to_owned()).collect();
        assert_eq!(run.failed, failed, "{variant}:\n{}", run.text);
        assert_eq!(
            run.passed.len() + run.failed.len(),
            4,
            "{variant}:\n{}",
            run.text
        );
        assert_eq!(run.code, i32::from(!run.failed.is_empty()), "{variant}");
    }
}

/// The `fslc` binary and the fsl checkout the ignored tests run against.
fn fsl() -> (PathBuf, PathBuf) {
    (
        PathBuf::from(std::env::var_os("FSLC").expect("FSLC names an fslc binary")),
        PathBuf::from(std::env::var_os("FSL_ROOT").expect("FSL_ROOT names a checkout")),
    )
}

fn drive(fslc: &Path, spec: &Path, directory: &Path, adapter: &[&str]) -> (i32, Value) {
    let output = Command::new(fslc)
        .arg("drive")
        .args(["--json-style", "compact"])
        .arg(spec)
        .arg("--adapter-cmd")
        .args(adapter)
        .current_dir(directory)
        .output()
        .expect("run fslc drive");
    let document = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "fslc drive printed no document ({error}): {}",
            String::from_utf8_lossy(&output.stderr)
        )
    });
    (output.status.code().expect("exit code"), document)
}

#[test]
#[ignore = "needs fsl-lang/fsl: FSLC=path/to/fslc FSL_ROOT=path/to/fsl cargo test --test wire_host -- --ignored"]
fn fslc_drive_through_the_host_matches_the_direct_adapter() {
    let (fslc, fsl_root) = fsl();
    let fixtures = fsl_root.join("rust/fslc/tests/fixtures/drive");

    // The schema copy and the checked-in input are what this fsl has.
    assert_eq!(
        std::fs::read(repository_root().join("schemas/adapter-wire.v1.schema.json")).expect("copy"),
        std::fs::read(fsl_root.join("schemas/fslc/adapter/adapter-wire.v1.schema.json"))
            .expect("fsl's schema"),
        "schemas/adapter-wire.v1.schema.json is not fsl's"
    );
    let printed = Command::new(&fslc)
        .args(["testgen-input", "counter.fsl"])
        .current_dir(&fixtures)
        .output()
        .expect("run fslc testgen-input");
    assert_eq!(printed.status.code(), Some(0));
    let without_version = |text: &[u8]| {
        let mut document: Value = serde_json::from_slice(text).expect("JSON");
        document
            .as_object_mut()
            .expect("object")
            .remove("fslc_version");
        document
    };
    assert_eq!(
        without_version(&printed.stdout),
        without_version(counter_input().as_bytes()),
        "tests/wire_host/counter.input.json is not what fslc testgen-input prints for counter.fsl"
    );

    for (variant, class) in VARIANTS {
        let directory = generate(&counter_input(), &[]);
        bind(&directory, "counter", class);
        matches_the_direct_adapter(variant, &directory);
    }
}

/// `fslc drive` of the counter through the host in `directory` gives the
/// document it gives with fsl's process adapter for the same `variant`, and
/// it is the expected one.
fn matches_the_direct_adapter(variant: &str, directory: &Path) {
    let (fslc, fsl_root) = fsl();
    let fixtures = fsl_root.join("rust/fslc/tests/fixtures/drive");
    let spec = fixtures.join("counter.fsl");
    let direct = fixtures.join("counter_adapter.py");
    let command = host_command(directory);
    let command = command.iter().map(String::as_str).collect::<Vec<_>>();
    let through_host = drive(&fslc, &spec, directory, &command);
    let direct_route = drive(
        &fslc,
        &spec,
        directory,
        &[&python(), direct.to_str().expect("UTF-8 path"), variant],
    );
    assert_eq!(through_host, direct_route, "{variant}");
    let (code, document) = through_host;
    let kinds = document["failures"]
        .as_array()
        .expect("failures")
        .iter()
        .map(|failure| failure["kind"].as_str().expect("kind"))
        .collect::<BTreeSet<_>>();
    let expected: &[&str] = match variant {
        "correct" => &[],
        "missing_guard" => &["unexpected_accept"],
        "missing_update" => &["state_mismatch"],
        "exception" => &["adapter_error"],
        _ => &["observation_ill_typed"],
    };
    assert_eq!(kinds.into_iter().collect::<Vec<_>>(), expected, "{variant}");
    assert_eq!(
        (code, document["result"].as_str()),
        if variant == "correct" {
            (0, Some("conformant"))
        } else {
            (1, Some("nonconformant"))
        },
        "{variant}"
    );
    assert_eq!(
        document["cases_run"], document["cases_planned"],
        "{variant}"
    );
}

/// The skill's script runs every transition of `fslc conformance` through the
/// host: exit 0 when all of them agree, 1 with the defect when one differs, 2
/// when the adapter does not run. The cart's state has an `Option` (`null` or
/// its value on the wire), the box's an `Option` in an `Option` (tagged); for
/// both, what the script takes for right is what `fslc drive` takes for right.
#[test]
#[ignore = "needs fsl-lang/fsl: FSLC=path/to/fslc FSL_ROOT=path/to/fsl cargo test --test wire_host -- --ignored"]
fn every_transition_of_the_skill_finds_what_differs() {
    let (fslc, fsl_root) = fsl();
    let python = python();
    let every_transition = |directory: &Path, vectors: &[u8], adapter: &[&str]| {
        let output = feed(
            Command::new(&python)
                .arg(repository_root().join("skills/fsl-testgen/scripts/every_transition.py"))
                .args(adapter)
                .env("PYTHONDONTWRITEBYTECODE", "1")
                .current_dir(directory),
            vectors.to_vec(),
        );
        let text = String::from_utf8(output.stdout).expect("UTF-8");
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.code(), text, stderr)
    };
    let fslc_prints = |command: &str, spec: &Path| {
        let mut run = Command::new(&fslc);
        run.arg(command).arg(spec);
        if command == "conformance" {
            run.args(["--depth", "4"]);
        }
        let output = run.output().expect("run fslc");
        assert_eq!(output.status.code(), Some(0), "fslc {command} {spec:?}");
        output.stdout
    };
    let host = [python.as_str(), "wire_host.py"];
    let fixtures = fsl_root.join("rust/fslc/tests/fixtures");
    for (spec, module, right, wrong, finding) in [
        (
            fixtures.join("drive/counter.fsl"),
            "counter",
            "Correct",
            "MissingGuard",
            "unexpected_accept close: ",
        ),
        (
            fsl_root.join("specs/cart_v1.fsl"),
            "../pytest_run/cart",
            "Conforming",
            "NonConforming",
            "state_mismatch checkout: ",
        ),
        (
            fixtures.join("nested_option_replay.fsl"),
            "nested_option",
            "Conforming",
            "Flattened",
            "state_mismatch fill: 1, for example wrap() fill()\n",
        ),
    ] {
        let vectors = fslc_prints("conformance", &spec);
        let document: Value = serde_json::from_slice(&vectors).expect("JSON");
        let count = document["vectors"].as_array().expect("vectors").len();
        let input = String::from_utf8(fslc_prints("testgen-input", &spec)).expect("UTF-8");

        let directory = generate(&input, &[]);
        bind(&directory, module, right);
        assert_eq!(
            every_transition(&directory, &vectors, &host),
            (
                Some(0),
                format!("{count} of {count} transitions checked, 0 differ\n"),
                String::new()
            ),
            "{module}.{right}"
        );
        let (code, driven) = drive(&fslc, &spec, &directory, &host);
        assert_eq!(
            (code, driven["result"].as_str()),
            (0, Some("conformant")),
            "{module}.{right}: {driven}"
        );

        let directory = generate(&input, &[]);
        bind(&directory, module, wrong);
        let (code, text, stderr) = every_transition(&directory, &vectors, &host);
        assert_eq!(code, Some(1), "{module}.{wrong}: {text}{stderr}");
        assert!(
            text.lines()
                .any(|line| format!("{line}\n").starts_with(finding)),
            "{module}.{wrong}: {text}"
        );
    }

    // The run does not happen: no such command, a process that ends without
    // an answer, an adapter that is not wired.
    let vectors = fslc_prints("conformance", &fixtures.join("drive/counter.fsl"));
    let unwired = generate(&counter_input(), &[]);
    for (adapter, reason) in [
        (&["./no-such-adapter"][..], "cannot start the adapter: "),
        (
            &[&python, "-c", ""],
            "stopped after 0 transitions: the adapter ended",
        ),
        (
            &host,
            "stopped after 0 transitions: adapter not wired: NotImplementedError",
        ),
    ] {
        let (code, text, stderr) = every_transition(&unwired, &vectors, adapter);
        assert_eq!(code, Some(2), "{adapter:?}: {text}{stderr}");
        assert!(text.starts_with(reason), "{adapter:?}: {text}{stderr}");
    }
}

// ---- The Vitest host ----------------------------------------------------------

/// The host is JavaScript whatever the spec and file names are.
#[test]
#[ignore = "needs Node.js"]
fn the_vitest_host_parses_for_every_golden() {
    for case in cases() {
        parses(
            Command::new("node").arg("--check"),
            &generate_for("vitest", &case.input, &[]).join("wire_host.mjs"),
        );
    }
}

/// The session rules are the pytest host's.
#[test]
#[ignore = "needs vitest: npm ci --prefix crates/fsl-testgen/tests/wire_host"]
fn the_vitest_host_keeps_the_session_rules() {
    let directory = vitest_counter("counter", "Correct");
    answers_a_session(&directory);
    runs_nothing_before_hello(&directory);
    ends_at_bye_and_at_the_end(&directory);
    refuses_another_session(&directory);
}

/// What the host makes of every answer a JavaScript adapter can give. Nothing
/// that is not a rejection becomes `{"ok":true}`, except a Promise, which is an
/// error, and an observation is sent as it is or refused: never one that
/// `JSON.stringify` would turn into another value.
#[test]
#[ignore = "needs vitest: npm ci --prefix crates/fsl-testgen/tests/wire_host"]
fn the_vitest_host_completes_what_the_language_contract_leaves_open() {
    let directory = vitest_counter("loose", "Loose");
    let error = |message: &str| json!({"error": {"message": message}});
    let mut requests = vec![hello_request(), bare("reset")];
    let mut expected = vec![hello_response(), json!({"ok": true})];
    for (action, response) in [
        ("returns_nothing", json!({"ok": true})),
        ("returns_null", json!({"ok": true})),
        ("returns_true", json!({"ok": true})),
        ("ok_with_extra", json!({"ok": true})),
        ("no_ok", json!({"ok": true})),
        ("ok_is_zero", json!({"ok": true})),
        ("reject_without_kind", json!({"ok": false})),
        ("write_fd_1", json!({"ok": true})),
        ("child_process", json!({"ok": true})),
        ("raise", error("TypeError: B")),
        ("raise_text", error("not an Error")),
        (
            "promise",
            error("step() returned a Promise; the suite's Adapter is synchronous"),
        ),
    ] {
        requests.push(step(action, json!({})));
        expected.push(response);
    }
    let kinds = schema()["$defs"]["rejection_kind"]["enum"].clone();
    for kind in kinds.as_array().expect("rejection_kind enum") {
        requests.push(step("reject", json!({ "kind": kind })));
        expected.push(json!({"ok": false, "kind": kind}));
    }
    for kind in [
        json!("bad_call"),
        json!("guard"),
        json!(["requires_failed"]),
        Value::Null,
    ] {
        requests.push(step("reject", json!({ "kind": kind })));
        expected.push(json!({"ok": false}));
    }
    let not_json = |what: &str| error(&format!("observe(): state.{what}, not a JSON value"));
    for (shape, response) in [
        ("missing", json!({"state": {"count": 0}})),
        (
            "extra",
            json!({"state": {"count": 0, "mode": "Open", "at": "noon"}}),
        ),
        (
            "nested",
            json!({"state": {"count": [{"a": [1, null]}], "mode": "Open"}}),
        ),
        ("list", error("observe() did not return a plain object")),
        (
            "promise",
            error("observe() returned a Promise; the suite's Adapter is synchronous"),
        ),
        ("nan", not_json("count is NaN")),
        ("undefined", not_json("count is undefined")),
        ("undefined_element", not_json("count[1] is undefined")),
        ("set", not_json("count is a Set object")),
        ("map", not_json("count.a is a Map object")),
        ("bigint", not_json("count is bigint")),
    ] {
        requests.extend([step("observe", json!({ "as": shape })), bare("observe")]);
        expected.extend([json!({"ok": true}), response]);
    }
    // A reset that fails leaves no adapter. There is one adapter for the
    // session, the one the suite made, as every generated test uses that one.
    requests.extend([
        step("fail_next_reset", json!({})),
        bare("reset"),
        bare("observe"),
        step("returns_nothing", json!({})),
        bare("reset"),
        step("count_instances", json!({})),
        bare("observe"),
    ]);
    expected.extend([
        json!({"ok": true}),
        error("RangeError: reset failed"),
        error("observe before a successful reset"),
        error("step before a successful reset"),
        json!({"ok": true}),
        json!({"ok": true}),
        json!({"state": {"count": 1, "mode": "Open"}}),
    ]);
    assert_eq!(session(&directory, &requests), expected);

    // `session` found the responses alone on the wire. What the adapter wrote
    // to stdout is on stderr.
    let output = host(&directory, &requests);
    let stderr = String::from_utf8_lossy(&output.stderr);
    for text in [
        "printed while the adapter is imported",
        "printed by step returns_nothing",
        "written to file descriptor 1",
        "printed by a child process",
    ] {
        assert!(stderr.contains(text), "{text}: {stderr}");
    }
}

/// An unwired suite's host fails every case at `reset`, however the suite was
/// generated; a host that cannot load the suite, or finds no Vitest, fails
/// `hello`.
#[test]
#[ignore = "needs vitest: npm ci --prefix crates/fsl-testgen/tests/wire_host"]
fn an_unwired_or_missing_vitest_adapter_fails() {
    for (_, flags) in unwired_modes() {
        let directory = generate_vitest(flags);
        let responses = session(
            &directory,
            &[
                hello_request(),
                bare("reset"),
                bare("observe"),
                step("add", json!({"n": 1})),
            ],
        );
        assert_eq!(responses[0], hello_response());
        for (response, message) in responses[1..].iter().zip([
            "adapter not wired: Error: wire your implementation: implement makeAdapter()",
            "observe before a successful reset",
            "step before a successful reset",
        ]) {
            assert_eq!(error_message(response), message);
        }
    }

    let no_suite = generate_vitest(&[]);
    std::fs::remove_file(no_suite.join("conformance.test.ts")).expect("remove the suite");
    let no_vitest = generate_for("vitest", &counter_input(), &[]);
    for directory in [no_suite, no_vitest] {
        for response in session(&directory, &[hello_request(), bare("reset")]) {
            assert!(
                error_message(&response)
                    .starts_with("cannot load the adapter from conformance.test.ts: "),
                "{response}"
            );
        }
    }
}

/// The host loads the suite with the project's own configuration, found from
/// the suite's directory upwards as Vitest does: here an alias.
#[test]
#[ignore = "needs vitest: npm ci --prefix crates/fsl-testgen/tests/wire_host"]
fn the_vitest_host_uses_the_project_configuration() {
    let project = generate_vitest(&[]);
    bind_vitest(&project, "counter", "Correct", "@app/counter");
    let tests = project.join("tests/conformance");
    std::fs::create_dir_all(&tests).expect("create tests/");
    for file in ["conformance.test.ts", "wire_host.mjs"] {
        std::fs::rename(project.join(file), tests.join(file)).expect("move");
    }
    let error = session(&tests, &[hello_request()]);
    assert!(error_message(&error[0]).contains("@app/counter"));
    std::fs::write(
        project.join("vitest.config.ts"),
        "import { fileURLToPath } from \"node:url\";\n\
         import { defineConfig } from \"vitest/config\";\n\
         export default defineConfig({\n\
         \x20 resolve: { alias: { \"@app\": fileURLToPath(new URL(\".\", import.meta.url)) } },\n\
         });\n",
    )
    .expect("write the configuration");
    answers_a_session(&tests);
    assert_eq!(vitest(&project), BTreeSet::new());
}

/// Run Vitest in `directory` and return the tests that failed. All four of the
/// counter's ran.
fn vitest(directory: &Path) -> BTreeSet<String> {
    let output = Command::new("node")
        .args([
            "node_modules/vitest/vitest.mjs",
            "run",
            "--reporter=json",
            "--outputFile=report.json",
        ])
        .current_dir(directory)
        .output()
        .expect("run vitest");
    let text = std::fs::read_to_string(directory.join("report.json")).unwrap_or_else(|error| {
        panic!(
            "vitest wrote no report ({error}): {}",
            String::from_utf8_lossy(&output.stderr)
        )
    });
    let report: Value = serde_json::from_str(&text).expect("JSON");
    let tests = report["testResults"][0]["assertionResults"]
        .as_array()
        .expect("assertionResults");
    assert_eq!(tests.len(), 4, "{report}");
    let failed = tests
        .iter()
        .filter(|test| test["status"] != "passed")
        .map(|test| test["title"].as_str().expect("title").to_owned())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        output.status.code(),
        Some(i32::from(!failed.is_empty())),
        "{report}"
    );
    failed
}

/// One adapter class for both routes: what each variant fails in the Vitest
/// suite, and the same `drive.v1` document through the host as with the direct
/// adapter.
#[test]
#[ignore = "needs vitest and fsl-lang/fsl: npm ci --prefix crates/fsl-testgen/tests/wire_host, FSLC and FSL_ROOT"]
fn the_vitest_suite_and_host_drive_one_adapter() {
    for (variant, class) in VARIANTS {
        let directory = vitest_counter("counter", class);
        let walk = "random-walk conformance (baked oracle trace)";
        let failed: &[&str] = match variant {
            "correct" | "missing_guard" => &[],
            "missing_update" => &[walk],
            _ => &["scenario: cover_reopen", walk],
        };
        assert_eq!(
            vitest(&directory),
            failed.iter().map(|&name| name.to_owned()).collect(),
            "{variant}"
        );
        matches_the_direct_adapter(variant, &directory);
    }
}
