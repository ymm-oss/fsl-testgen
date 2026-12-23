// SPDX-License-Identifier: Apache-2.0

//! The hosts of the Dart, Kotlin, `PHPUnit` and Swift suites. Each test builds
//! one project per input, whose `makeAdapter()` returns the adapter that
//! `FSL_FIXTURE` names (`Adapters.*`), and then only starts it. All of them are
//! ignored by default: they need the language, its test framework (README.md
//! says how to install it) and fsl-lang/fsl.

use super::*;

struct Language {
    target: &'static str,
    /// Where the suite and the host belong in a project.
    tests: &'static str,
    /// The line of the generated suite a user replaces, and its replacement.
    wire: [&'static str; 2],
    /// `cover_reopen` and the walk, as the framework names them.
    reopen: &'static str,
    walk: &'static str,
}

const DART: Language = Language {
    target: "dart",
    tests: "test",
    wire: [
        "import 'package:test/test.dart';\n",
        "import 'package:test/test.dart';\nimport 'adapters.dart';\n",
    ],
    reopen: "scenario: cover_reopen",
    walk: "random-walk conformance (baked oracle trace)",
};
const KOTLIN: Language = Language {
    target: "kotlin",
    tests: ".",
    wire: [
        "fun makeAdapter(): Adapter? = null\n",
        "fun makeAdapter(): Adapter? = fixtureAdapter()\n",
    ],
    reopen: "scenario_cover_reopen()",
    walk: "randomWalkConformance()",
};
const PHP: Language = Language {
    target: "phpunit",
    tests: "tests",
    wire: [
        "        throw new \\RuntimeException('wire your implementation: implement makeAdapter()');\n",
        "        require_once __DIR__ . '/Adapters.php';\n        return fixtureAdapter();\n",
    ],
    reopen: "testScenario_cover_reopen",
    walk: "testRandomWalkConformance",
};
const SWIFT: Language = Language {
    target: "swift",
    tests: "Tests/FixtureTests",
    wire: [
        "    throw FSLNotWired.notWired\n",
        "    return fixtureAdapter()\n",
    ],
    reopen: "scenario_cover_reopen()",
    walk: "randomWalkConformance()",
};

fn variable(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set (tests/wire_host/README.md)"))
}

/// The class path of the compiled Kotlin suite.
fn kotlin_classpath() -> String {
    let library = PathBuf::from(variable("KOTLIN_HOME")).join("lib");
    let mut path = "classes".to_owned();
    for jar in [
        "kotlin-stdlib.jar",
        "kotlin-test.jar",
        "kotlin-test-junit5.jar",
    ] {
        path.push(':');
        path.push_str(library.join(jar).to_str().expect("UTF-8 path"));
    }
    path + ":" + &variable("JUNIT_CONSOLE")
}

/// Run a compiler that has to succeed. `swift build` itself sometimes crashes
/// (a segmentation fault, about once in 40 builds with Swift 6.4), so a compiler
/// that a signal ended is started once more; one that reports an error is not.
fn succeed(command: &mut Command) {
    let mut run = || {
        command
            .output()
            .unwrap_or_else(|error| panic!("cannot run {command:?}: {error}"))
    };
    let mut output = run();
    if output.status.code().is_none() {
        eprintln!("the compiler ended with {}; once more", output.status);
        output = run();
    }
    assert!(
        output.status.success(),
        "{command:?}: {}\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

impl Language {
    /// Generate the suite and the host for `input` into a new project, wired or
    /// not, and compile it.
    fn project(&self, input: &str, wired: bool, flags: &[&str]) -> PathBuf {
        let generated = generate_for(self.target, input, flags);
        let project = scratch("wire-host-project");
        let tests = project.join(self.tests);
        std::fs::create_dir_all(&tests).expect("create the test directory");
        let mut edited = 0;
        for entry in std::fs::read_dir(&generated).expect("read the output") {
            let from = entry.expect("entry").path();
            let mut text = std::fs::read_to_string(&from).expect("read a generated file");
            if wired && text.contains(self.wire[0]) {
                text = text.replace(self.wire[0], self.wire[1]);
                if self.target == "dart" {
                    let body = text
                        .find("\nAdapter makeAdapter() =>")
                        .expect("makeAdapter()");
                    let end = body + text[body..].find(';').expect("its end");
                    text.replace_range(body..end, "\nAdapter makeAdapter() => fixtureAdapter()");
                }
                edited += 1;
            }
            std::fs::write(tests.join(from.file_name().expect("name")), text).expect("write");
        }
        assert_eq!(edited, usize::from(wired), "{}: makeAdapter()", self.target);
        let copy = |from: &str, to: PathBuf| {
            std::fs::copy(fixture(from), to).unwrap_or_else(|error| panic!("{from}: {error}"));
        };
        match self.target {
            "dart" => {
                std::fs::create_dir(project.join(".dart_tool")).expect("create .dart_tool");
                for file in [
                    "pubspec.yaml",
                    "pubspec.lock",
                    ".dart_tool/package_config.json",
                ] {
                    copy(&format!("dart/{file}"), project.join(file));
                }
                if wired {
                    copy("dart/adapters.dart", tests.join("adapters.dart"));
                }
            }
            "kotlin" => {
                if wired {
                    copy("kotlin/Adapters.kt", tests.join("Adapters.kt"));
                }
                std::fs::create_dir(project.join("classes")).expect("create classes");
                let sources = std::fs::read_dir(&project)
                    .expect("read the project")
                    .map(|entry| entry.expect("entry").path())
                    .filter(|path| path.extension().is_some_and(|end| end == "kt"));
                // -Werror: a host that warns would break a project that has it.
                succeed(
                    Command::new(PathBuf::from(variable("KOTLIN_HOME")).join("bin/kotlinc"))
                        .args(["-Werror", "-d", "classes", "-cp", &kotlin_classpath()])
                        .args(sources)
                        .current_dir(&project),
                );
            }
            "phpunit" => {
                copy("php/Adapters.php", tests.join("Adapters.php"));
                #[cfg(unix)]
                std::os::unix::fs::symlink(fixture("php/vendor"), project.join("vendor"))
                    .expect("link vendor");
            }
            _ => {
                copy("swift/Package.swift", project.join("Package.swift"));
                if wired {
                    copy("swift/Adapters.swift", tests.join("Adapters.swift"));
                }
                succeed(
                    Command::new("swift")
                        .args(["build", "--build-tests", "-Xswiftc", "-warnings-as-errors"])
                        .current_dir(&project),
                );
            }
        }
        project
    }

    /// Start the host of `project` with the adapter `name` from now on
    /// (`host_command` reads the file).
    fn select(&self, project: &Path, name: &str) {
        let classpath;
        let start: &[&str] = match self.target {
            "dart" => &["dart", "test/wire_host.dart"],
            "kotlin" => {
                classpath = kotlin_classpath();
                &["java", "-cp", &classpath, "FslWireHost"]
            }
            "phpunit" => &["php", "tests/wire_host.php"],
            _ => &["sh", "Tests/FixtureTests/wire_host.sh"],
        };
        let mut command = vec!["env".to_owned(), format!("FSL_FIXTURE={name}")];
        command.extend(start.iter().map(|&word| word.to_owned()));
        std::fs::write(project.join(HOST_COMMAND), json!(command).to_string()).expect("write");
    }

    /// Run the generated suite with the adapter `name` and return the tests
    /// that failed. All of `count` ran.
    fn suite(&self, project: &Path, name: &str, count: usize) -> BTreeSet<String> {
        let mut command = Command::new(match self.target {
            "kotlin" => "java",
            "phpunit" => "php",
            target => target,
        });
        let report = match self.target {
            "dart" => {
                command.args(["test", "--reporter", "json"]);
                None
            }
            "kotlin" => {
                command.args(["-jar", &variable("JUNIT_CONSOLE"), "execute"]);
                command.args(["--scan-class-path=classes", "--reports-dir=reports"]);
                command.args(["--class-path", &kotlin_classpath()]);
                Some("reports/TEST-junit-jupiter.xml")
            }
            "phpunit" => {
                command.args(["vendor/bin/phpunit", "--no-configuration"]);
                command.args(["--log-junit", "report.xml", "tests"]);
                Some("report.xml")
            }
            _ => {
                command.args(["test", "--skip-build", "--disable-xctest"]);
                command.args(["--xunit-output", "report.xml"]);
                Some("report.xml")
            }
        };
        let output = command
            .env("FSL_FIXTURE", name)
            .current_dir(project)
            .output()
            .expect("run the suite");
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let text = format!("{stdout}{}", String::from_utf8_lossy(&output.stderr));
        let (all, failed) = match report {
            Some(file) => {
                // SwiftPM's older build system writes the Swift Testing results
                // to a second file.
                let own = project.join("report-swift-testing.xml");
                let file = if own.exists() {
                    own
                } else {
                    project.join(file)
                };
                junit(
                    &std::fs::read_to_string(&file)
                        .unwrap_or_else(|error| panic!("{}: {error}\n{text}", file.display())),
                )
            }
            None => dart_tests(&stdout),
        };
        assert_eq!(all, count, "{}:\n{text}", self.target);
        assert_eq!(output.status.success(), failed.is_empty(), "{text}");
        failed
    }
}

/// The number of test cases in a `JUnit` report that were not skipped, and the
/// names of those that failed.
fn junit(report: &str) -> (usize, BTreeSet<String>) {
    let mut all = 0;
    let mut failed = BTreeSet::new();
    for case in report.split("<testcase ").skip(1) {
        let head = case.split('>').next().expect("a tag");
        let body = if head.ends_with('/') {
            ""
        } else {
            case.split("</testcase>").next().expect("a test case")
        };
        if body.contains("<skipped") {
            continue;
        }
        all += 1;
        if body.contains("<failure") || body.contains("<error") {
            let head = format!(" {head}");
            let name = head.split_once(" name=\"").expect("a name").1;
            let name = name.split('"').next().expect("its end");
            failed.insert(name.to_owned());
        }
    }
    (all, failed)
}

/// The same from the lines of `dart test --reporter json`.
fn dart_tests(lines: &str) -> (usize, BTreeSet<String>) {
    let events = lines
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("a JSON line"))
        .collect::<Vec<_>>();
    let mut all = 0;
    let mut failed = BTreeSet::new();
    for done in events
        .iter()
        .filter(|event| event["type"] == "testDone" && event["hidden"] == false)
    {
        all += 1;
        if done["result"] != "success" {
            let start = events
                .iter()
                .find(|event| event["test"]["id"] == done["testID"])
                .expect("testStart");
            failed.insert(start["test"]["name"].as_str().expect("name").to_owned());
        }
    }
    (all, failed)
}

/// Every rule of a session, the suite and `fslc drive` for the counter's
/// variants, and every kind of value, with one adapter for both.
fn drives_one_adapter(language: &Language) {
    let counter = language.project(&counter_input(), true, &[]);
    language.select(&counter, "correct");
    answers_a_session(&counter);
    runs_nothing_before_hello(&counter);
    ends_at_bye_and_at_the_end(&counter);
    refuses_another_session(&counter);
    for line in ["{\"type\":\"reset\"", "[]", "nonsense"] {
        let [program, arguments @ ..] = &host_command(&counter)[..] else {
            panic!("a command")
        };
        let output = feed(
            Command::new(program).args(arguments).current_dir(&counter),
            format!("{line}\n").into_bytes(),
        );
        let response: Value = serde_json::from_slice(&output.stdout).expect("one JSON line");
        let expected = if line == "[]" {
            "a request is a JSON object"
        } else {
            "not a JSON line: "
        };
        if language.target != "phpunit" || line == "[]" {
            assert!(error_message(&response).starts_with(expected), "{response}");
        }
    }

    for (variant, _) in VARIANTS {
        // Swift's Adapter cannot throw: there the variant traps, which ends the
        // suite as it ends the host.
        let traps = language.target == "swift" && variant == "exception";
        language.select(&counter, variant);
        if traps {
            let (fslc, fsl_root) = fsl();
            let spec = fsl_root.join("rust/fslc/tests/fixtures/drive/counter.fsl");
            let command = host_command(&counter);
            let command = command.iter().map(String::as_str).collect::<Vec<_>>();
            let (code, document) = drive(&fslc, &spec, &counter, &command);
            assert_eq!(
                (code, document["result"].as_str()),
                (1, Some("nonconformant"))
            );
            for failure in document["failures"].as_array().expect("failures") {
                assert_eq!(failure["kind"], "adapter_crash", "{failure}");
            }
            continue;
        }
        let failed: &[&str] = match variant {
            "correct" | "missing_guard" => &[],
            "missing_update" => &[language.walk],
            _ => &[language.reopen, language.walk],
        };
        assert_eq!(
            language.suite(&counter, variant, 4),
            failed.iter().map(|&name| name.to_owned()).collect(),
            "{variant}"
        );
        matches_the_direct_adapter(variant, &counter);
    }

    let (fslc, _) = fsl();
    let spec = fixture("shapes.fsl");
    let printed = Command::new(&fslc)
        .arg("testgen-input")
        .arg(&spec)
        .output()
        .expect("run fslc testgen-input");
    let input = String::from_utf8(printed.stdout).expect("UTF-8");
    let scenarios = serde_json::from_str::<Value>(&input).expect("JSON")["scenarios"]
        .as_array()
        .expect("scenarios")
        .len();
    let shapes = language.project(&input, true, &[]);
    language.select(&shapes, "shapes");
    assert_eq!(
        language.suite(&shapes, "shapes", scenarios + 1),
        BTreeSet::new()
    );
    let command = host_command(&shapes);
    let command = command.iter().map(String::as_str).collect::<Vec<_>>();
    let (code, document) = drive(&fslc, &spec, &shapes, &command);
    assert_eq!(
        (code, document["result"].as_str()),
        (0, Some("conformant")),
        "{document}"
    );
}

/// The answers of the `loose` adapter: `(action, params, response)`, where a
/// response that is a string is the start of an error, and `observe` gives the
/// response of the observation that follows.
fn completes_the_contract(language: &Language, own: Vec<(&str, Value, Value)>, stderr: &[&str]) {
    let project = language.project(&counter_input(), true, &[]);
    language.select(&project, "loose");
    let mut cases = vec![
        ("returns_null", json!({}), json!({"ok": true})),
        ("ok_with_kind", json!({}), json!({"ok": true})),
    ];
    let kinds = schema()["$defs"]["rejection_kind"]["enum"].clone();
    for kind in kinds.as_array().expect("rejection_kind enum") {
        cases.push((
            "reject",
            json!({ "kind": kind }),
            json!({"ok": false, "kind": kind}),
        ));
    }
    for kind in [json!("bad_call"), json!("guard"), Value::Null] {
        cases.push(("reject", json!({ "kind": kind }), json!({"ok": false})));
    }
    cases.extend([
        (
            "observe",
            json!({"as": "missing"}),
            json!({"state": {"count": 0}}),
        ),
        (
            "observe",
            json!({"as": "extra"}),
            json!({"state": {"count": 0, "mode": "Open", "at": "noon"}}),
        ),
        (
            "observe",
            json!({"as": "fraction"}),
            json!({"state": {"count": 1.0, "mode": "Open"}}),
        ),
        (
            "observe",
            json!({"as": "nan"}),
            json!("observe(): state.count is "),
        ),
    ]);
    // Every value comes back as it went: the reader and the writer of the host.
    for value in [
        json!(-2_147_483_649_i64),
        json!(i64::MAX),
        json!(true),
        json!("a\"\\/\u{8}\n\u{1f}é\u{1F600}$x"),
        json!([[], [1, null, {"a": {"b": [false]}}]]),
    ] {
        cases.push((
            "echo",
            json!({ "value": value }),
            json!({"state": {"count": value, "mode": "Open"}}),
        ));
    }
    cases.extend(own);
    // One adapter per makeAdapter(), one makeAdapter() per reset.
    cases.push((
        "count_instances",
        json!({}),
        json!({"state": {"count": 1, "mode": "Open"}}),
    ));
    let mut requests = vec![hello_request(), bare("reset")];
    let mut expected = vec![hello_response(), json!({"ok": true})];
    for (action, params, response) in cases {
        requests.push(step(action, params));
        if ["observe", "echo", "count_instances"].contains(&action) {
            requests.push(bare("observe"));
            expected.push(json!({"ok": true}));
        } else if action.ends_with("_next_reset") {
            // Refused until a reset succeeds, never answered by the adapter of
            // the case before.
            requests.extend([bare("reset"), bare("observe"), bare("reset")]);
            expected.extend([
                json!({"ok": true}),
                response,
                json!("observe before a successful reset"),
                json!({"ok": true}),
            ]);
            continue;
        }
        expected.push(response);
    }
    let resets = requests
        .iter()
        .filter(|request| request["type"] == "reset")
        .count();
    expected.last_mut().expect("the count")["state"]["count"] = json!(resets);
    let responses = session(&project, &requests);
    assert_eq!(responses.len(), expected.len());
    for ((response, expected), request) in responses.iter().zip(&expected).zip(&requests) {
        if let Some(start) = expected.as_str() {
            assert!(
                error_message(response).starts_with(start),
                "{request}: {response}, not {start}"
            );
        } else {
            assert_eq!(response, expected, "{request}");
        }
    }

    // `session` found the responses alone on the wire. What was written to
    // stdout is on stderr.
    let output = host(&project, &requests);
    let written = String::from_utf8_lossy(&output.stderr);
    for text in stderr {
        assert!(written.contains(text), "{text}: {written}");
    }
}

/// An unwired suite answers `hello` and fails every case at `reset`.
fn fails_unwired(language: &Language, flags: &[&str], message: &str) {
    let project = language.project(&counter_input(), false, flags);
    language.select(&project, "correct");
    let responses = session(&project, &[hello_request(), bare("reset"), bare("observe")]);
    assert_eq!(responses[0], hello_response());
    let text = error_message(&responses[1]);
    assert!(text.contains("adapter not wired"), "{text}");
    assert!(text.contains(message), "{text}");
    assert_eq!(
        error_message(&responses[2]),
        "observe before a successful reset"
    );
}

#[test]
#[ignore = "needs Dart and fsl-lang/fsl (tests/wire_host/README.md)"]
fn dart_suite_and_host_drive_one_adapter() {
    drives_one_adapter(&DART);
}

#[test]
#[ignore = "needs Dart (tests/wire_host/README.md)"]
fn dart_host_completes_what_the_language_contract_leaves_open() {
    completes_the_contract(
        &DART,
        vec![
            ("write_fd_1", json!({}), json!({"ok": true})),
            ("child_process", json!({}), json!({"ok": true})),
            ("raise", json!({}), json!("Bad state: B")),
            (
                "observe",
                json!({"as": "set"}),
                json!("observe(): state.count[0] is a "),
            ),
            (
                "observe",
                json!({"as": "object"}),
                json!("observe(): state.count is a Encodable, not a JSON value"),
            ),
            (
                "observe",
                json!({"as": "int_key"}),
                json!("observe(): the key 0 in state.count is not a String"),
            ),
            (
                "fail_next_reset",
                json!({}),
                json!("RangeError: reset failed"),
            ),
            (
                "async_next_reset",
                json!({}),
                json!("reset() returned a Future; the suite's Adapter is synchronous"),
            ),
        ],
        &[
            "printed by step returns_null",
            "written to stdout by returns_null",
            "written to file descriptor 1",
        ],
    );
    for (_, flags) in unwired_modes() {
        fails_unwired(&DART, flags, "implement makeAdapter()");
    }
}

#[test]
#[ignore = "needs Kotlin and fsl-lang/fsl (tests/wire_host/README.md)"]
fn kotlin_suite_and_host_drive_one_adapter() {
    drives_one_adapter(&KOTLIN);
}

#[test]
#[ignore = "needs Kotlin (tests/wire_host/README.md)"]
fn kotlin_host_completes_what_the_language_contract_leaves_open() {
    completes_the_contract(
        &KOTLIN,
        vec![
            ("raise", json!({}), json!("IllegalStateException: B")),
            ("raise_error", json!({}), json!("NotImplementedError: ")),
            (
                "observe",
                json!({"as": "set"}),
                json!("observe(): state.count[0] is a TreeSet, not a JSON value"),
            ),
            (
                "observe",
                json!({"as": "int_key"}),
                json!("observe(): the key 0 in state.count is not a String"),
            ),
            (
                "fail_next_reset",
                json!({}),
                json!("IllegalStateException: reset failed"),
            ),
        ],
        &["printed by step returns_null"],
    );
    fails_unwired(&KOTLIN, &[], "implement makeAdapter()");
}

#[test]
#[ignore = "needs PHPUnit and fsl-lang/fsl (tests/wire_host/README.md)"]
fn phpunit_suite_and_host_drive_one_adapter() {
    drives_one_adapter(&PHP);
}

#[test]
#[ignore = "needs PHPUnit (tests/wire_host/README.md)"]
fn phpunit_host_completes_what_the_language_contract_leaves_open() {
    completes_the_contract(
        &PHP,
        vec![
            ("returns_true", json!({}), json!({"ok": true})),
            ("no_ok", json!({}), json!({"ok": true})),
            ("ok_is_zero", json!({}), json!({"ok": true})),
            (
                "reject",
                json!({"kind": ["requires_failed"]}),
                json!({"ok": false}),
            ),
            ("write_fd_1", json!({}), json!({"ok": true})),
            ("child_process", json!({}), json!({"ok": true})),
            ("warn", json!({}), json!({"ok": true})),
            ("raise", json!({}), json!("DomainException: B")),
            (
                "raise_error",
                json!({}),
                json!("DivisionByZeroError: Division by zero"),
            ),
            (
                "observe",
                json!({"as": "object"}),
                json!("observe(): state.count[0] is a ArrayObject, not a JSON value"),
            ),
            (
                "observe",
                json!({"as": "enum"}),
                json!("observe(): state.mode is a Mode, not a JSON value"),
            ),
            (
                "observe",
                json!({"as": "bytes"}),
                json!("JsonException: Malformed UTF-8"),
            ),
            (
                "fail_next_reset",
                json!({}),
                json!("RangeException: reset failed"),
            ),
        ],
        &[
            "printed while the adapter is loaded",
            "printed by step returns_null",
            "written to file descriptor 1",
            "printed by a child process",
        ],
    );
    for (_, flags) in unwired_modes() {
        fails_unwired(&PHP, flags, "implement makeAdapter()");
    }

    // The suite in a namespace, a bootstrap file named as the argument, and
    // neither of them.
    let project = PHP.project(&counter_input(), true, &[]);
    let suite = project.join("tests/CounterConformanceTest.php");
    let text = std::fs::read_to_string(&suite).expect("read the suite");
    let adapters = project.join("tests/Adapters.php");
    let adapter = std::fs::read_to_string(&adapters).expect("read the adapters");
    let namespaced = |text: &str| {
        text.replace(
            "declare(strict_types=1);\n",
            "declare(strict_types=1);\nnamespace App\\Tests;\nuse Exception;\n",
        )
    };
    std::fs::write(&suite, namespaced(&text)).expect("write the suite");
    std::fs::write(&adapters, namespaced(&adapter)).expect("write the adapters");
    PHP.select(&project, "correct");
    answers_a_session(&project);
    std::fs::rename(project.join("vendor"), project.join("packages")).expect("rename vendor");
    let refused = session(&project, &[hello_request(), bare("reset")]);
    for response in &refused {
        assert!(
            error_message(response).starts_with(
                "cannot load the adapter from CounterConformanceTest.php: no vendor/autoload.php"
            ),
            "{response}"
        );
    }
    std::fs::write(
        project.join(HOST_COMMAND),
        json!([
            "env",
            "FSL_FIXTURE=correct",
            "php",
            "tests/wire_host.php",
            "packages/autoload.php"
        ])
        .to_string(),
    )
    .expect("write");
    answers_a_session(&project);
}

#[test]
#[ignore = "needs Swift and fsl-lang/fsl (tests/wire_host/README.md)"]
fn swift_suite_and_host_drive_one_adapter() {
    drives_one_adapter(&SWIFT);
}

#[test]
#[ignore = "needs Swift (tests/wire_host/README.md)"]
fn swift_host_completes_what_the_language_contract_leaves_open() {
    completes_the_contract(
        &SWIFT,
        vec![
            ("write_fd_1", json!({}), json!({"ok": true})),
            ("child_process", json!({}), json!({"ok": true})),
            (
                "observe",
                json!({"as": "object"}),
                json!("observe(): state.count[0] is of type Opaque, not a JSON value"),
            ),
            (
                "observe",
                json!({"as": "nil"}),
                json!("observe(): state.count is of type Optional<Int>, not a JSON value"),
            ),
        ],
        &[
            "printed by step returns_null",
            "written to file descriptor 1",
            "printed by a child process",
        ],
    );
    fails_unwired(&SWIFT, &[], "implement makeAdapter()");
    fails_unwired(&SWIFT, &["--allow-unwired"], "notWired");

    // Tests that were never built: an error at once, not a silent wait.
    let generated = generate_for("swift", &counter_input(), &[]);
    std::fs::copy(
        fixture("swift/Package.swift"),
        generated.join("Package.swift"),
    )
    .expect("copy");
    let output = feed(
        Command::new("sh")
            .arg("wire_host.sh")
            .current_dir(&generated),
        format!("{}\n", hello_request()).into_bytes(),
    );
    assert_ne!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("build the tests first"),
        "{output:?}"
    );
}

/// `fslc drive` kills the adapter command after a timeout. `swift test` runs the
/// tests in another process group, so an adapter that hangs has to end by itself.
#[test]
#[ignore = "needs Swift (tests/wire_host/README.md)"]
fn swift_host_ends_when_its_script_is_killed() {
    let project = SWIFT.project(&counter_input(), true, &[]);
    let temporary = project.join("temporary");
    std::fs::create_dir(&temporary).expect("create the directory");
    // `swift test` has temporary files of its own there.
    let pipes = || {
        std::fs::read_dir(&temporary)
            .expect("read it")
            .filter(|entry| {
                let path = entry.as_ref().expect("entry").path();
                path.join("requests").exists()
            })
            .count()
    };
    let mut script = Command::new("sh")
        .arg("Tests/FixtureTests/wire_host.sh")
        .env("FSL_FIXTURE", "loose")
        .env("TMPDIR", &temporary)
        .current_dir(&project)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start the script");
    let mut requests = script.stdin.take().expect("stdin");
    for request in [hello_request(), bare("reset"), step("hang", json!({}))] {
        writeln!(requests, "{request}").expect("send");
    }
    let mut responses = std::io::BufReader::new(script.stdout.take().expect("stdout"));
    for _ in 0..2 {
        std::io::BufRead::read_line(&mut responses, &mut String::new()).expect("a response");
    }
    assert_eq!(pipes(), 1);
    script.kill().expect("kill the script");
    script.wait().expect("reap the script");
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while pipes() > 0 {
        assert!(
            std::time::Instant::now() < end,
            "the test process is still there"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Every golden's host is a program, whatever the names in the spec are.
fn parses_for_every_golden(target: &str, host: &str, parser: &[&str]) {
    for case in cases() {
        parses(
            Command::new(parser[0]).args(&parser[1..]),
            &generate_for(target, &case.input, &[]).join(host),
        );
    }
}

#[test]
#[ignore = "needs Dart (tests/wire_host/README.md)"]
fn dart_host_parses_for_every_golden() {
    parses_for_every_golden(
        "dart",
        "wire_host.dart",
        &["dart", "format", "--output=none"],
    );
}

#[test]
#[ignore = "needs PHP (tests/wire_host/README.md)"]
fn phpunit_host_parses_for_every_golden() {
    parses_for_every_golden("phpunit", "wire_host.php", &["php", "-l"]);
}

#[test]
#[ignore = "needs Swift (tests/wire_host/README.md)"]
fn swift_host_parses_for_every_golden() {
    parses_for_every_golden("swift", "WireHost.swift", &["swiftc", "-parse"]);
}

/// Kotlin has no parser of its own, so this compiles the spec with the most
/// unusual names.
#[test]
#[ignore = "needs Kotlin (tests/wire_host/README.md)"]
fn kotlin_host_compiles_with_escaped_names() {
    let case = cases()
        .into_iter()
        .find(|case| case.name == "escaped-name")
        .expect("the golden escaped-name");
    KOTLIN.project(&case.input, false, &[]);
}
