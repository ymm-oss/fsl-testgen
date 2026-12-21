// SPDX-License-Identifier: Apache-2.0

//! The vendored `testgen-input.v1` schema accepts the golden inputs, and each
//! reader accepts exactly the versions its vendored schema lists.

mod support;

use serde_json::Value;
use support::{cases, repository_root};

fn schema(name: &str) -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(repository_root().join("schemas").join(name))
            .unwrap_or_else(|error| panic!("read {name}: {error}")),
    )
    .unwrap_or_else(|error| panic!("{name} is not JSON: {error}"))
}

fn validator() -> jsonschema::Validator {
    let mut registry = jsonschema::Registry::new();
    let referenced = [
        "testgen-trace.v1.schema.json",
        "kernel.v1.schema.json",
        "test-plan.v1.schema.json",
    ]
    .map(schema);
    for resource in &referenced {
        registry = registry
            .add(resource["$id"].as_str().expect("$id"), resource)
            .expect("schema resource");
    }
    let registry = registry.prepare().expect("schema registry");
    jsonschema::options()
        .with_registry(&registry)
        .build(&schema("testgen-input.v1.schema.json"))
        .expect("testgen-input schema compiles")
}

fn schema_errors(validator: &jsonschema::Validator, document: &Value) -> Vec<String> {
    validator
        .iter_errors(document)
        .map(|error| format!("{}: {error}", error.instance_path()))
        .collect()
}

/// Cases whose document does not validate, and why.
///
/// Known upstream defect (fsl-lang/fsl): for governance and ai-component specs
/// the embedded Public Kernel v1 carries spans with a zero line or column
/// (`end_line: 0`, `end_column: 0` in the golden), which `kernel.v1` forbids
/// (`minimum: 1`); `fslc kernel` prints the same spans. Such a document still passes the reader's cross-checks and
/// reproduces `fslc testgen`. The exception is exact: the document must fail, and must validate once
/// those zeros are replaced, so the day the Kernel is fixed this test says to
/// remove the exception.
const KERNEL_BREAKS_ITS_SCHEMA: [&str; 1] = ["governance"];

#[test]
fn golden_inputs_validate_against_the_vendored_schema() {
    let validator = validator();
    let mut excepted = Vec::new();
    for case in cases() {
        let errors = schema_errors(&validator, &case.document());
        if KERNEL_BREAKS_ITS_SCHEMA.contains(&case.name) {
            assert!(
                !errors.is_empty(),
                "{}: the Kernel now validates; remove the exception",
                case.name
            );
            let mut repaired = case.document();
            // The same document validates once its spans are legal.
            fn fix_spans(value: &mut Value) {
                match value {
                    Value::Object(object) => {
                        for (key, member) in object.iter_mut() {
                            if matches!(key.as_str(), "line" | "column" | "end_line" | "end_column")
                                && *member == 0
                            {
                                *member = Value::from(1);
                            } else {
                                fix_spans(member);
                            }
                        }
                    }
                    Value::Array(items) => items.iter_mut().for_each(fix_spans),
                    _ => {}
                }
            }
            fix_spans(&mut repaired["kernel"]);
            assert_eq!(
                schema_errors(&validator, &repaired),
                Vec::<String>::new(),
                "{}: zero spans in the Kernel are the only violation",
                case.name
            );
            excepted.push(case.name);
            continue;
        }
        assert_eq!(errors, Vec::<String>::new(), "{}", case.name);
    }
    assert_eq!(excepted, KERNEL_BREAKS_ITS_SCHEMA);
}

/// The schema is closed where the reader is: a document the reader rejects
/// for an unknown member does not validate either.
#[test]
fn the_schema_rejects_what_it_should() {
    let validator = validator();
    let case = cases()
        .into_iter()
        .find(|case| case.name == "kernel")
        .expect("kernel case");
    let mut unknown = case.document();
    unknown["surprise"] = Value::from(1);
    assert!(!schema_errors(&validator, &unknown).is_empty());
    let mut no_kernel = case.document();
    no_kernel["kernel"] = Value::Null;
    assert!(!schema_errors(&validator, &no_kernel).is_empty());
}

/// Whether `error` rejects `version` as a `schema_version`, rather than for
/// another reason (`kernel_schema_version` is a different field).
fn rejects_version(error: &str, version: &str) -> bool {
    let needle = format!("schema_version '{version}'");
    error
        .match_indices(&needle)
        .any(|(index, _)| !error[..index].ends_with('_'))
}

/// A reader under test: the result of reading a document that carries the
/// given `schema_version` where the contract is checked.
type Reader = dyn Fn(&str) -> Result<(), String>;

/// Each reader accepts exactly the `schema_version`s its vendored schema
/// lists: the listed versions are accepted, and the next minor, the next
/// patch and the next major past them are not (fsl-lang/fsl
/// `docs/design/DESIGN-kernel-contract.md`, "Versioning and compatibility").
/// The embedded Kernel, walk and test plan are read through a whole document;
/// the test plan has the identity fields only, enough to reach its version
/// check. The versions of the test plan are those `test-plan.v1` lists and
/// `testgen-input.v1` lets it embed (`test_plan` pins `1.0.0`).
#[test]
fn every_reader_accepts_exactly_the_versions_its_schema_lists() {
    let golden = cases()
        .into_iter()
        .find(|case| case.name == "kernel")
        .expect("kernel case")
        .document();
    let through_document = |pointer: &'static str| {
        let golden = golden.clone();
        move |version: &str| {
            let mut document = golden.clone();
            *document.pointer_mut(pointer).expect("member") = Value::from(version);
            fsl_testgen_core::TestgenInput::from_document(&document).map(|_| ())
        }
    };
    let test_plan = |version: &str| {
        fsl_testgen_core::validate_test_plan_v1(&serde_json::json!({
            "$schema": "https://fsl.dev/schemas/fslc/kernel/test-plan.v1.schema.json",
            "schema_version": version,
        }))
    };
    let own = |name: &str| schema(name)["properties"]["schema_version"].clone();
    let embedded_plan = vec![
        own("test-plan.v1.schema.json"),
        schema("testgen-input.v1.schema.json")["properties"]["test_plan"]["allOf"][0]["properties"]
            ["schema_version"]
            .clone(),
    ];
    let readers: [(&str, Vec<Value>, Box<Reader>); 4] = [
        (
            "testgen-input.v1.schema.json",
            vec![own("testgen-input.v1.schema.json")],
            Box::new(through_document("/schema_version")),
        ),
        (
            "kernel.v1.schema.json",
            vec![own("kernel.v1.schema.json")],
            Box::new(through_document("/kernel/schema_version")),
        ),
        (
            "testgen-trace.v1.schema.json",
            vec![own("testgen-trace.v1.schema.json")],
            Box::new(through_document("/walk/schema_version")),
        ),
        (
            "test-plan.v1.schema.json",
            embedded_plan,
            Box::new(test_plan),
        ),
    ];
    for (name, subschemas, reader) in readers {
        // The versions every subschema lists.
        let mut listed: Option<Vec<String>> = None;
        for subschema in &subschemas {
            let versions = match (subschema.get("const"), subschema.get("enum")) {
                (Some(single), None) => vec![single.clone()],
                (None, Some(Value::Array(many))) => many.clone(),
                _ => panic!("{name}: schema_version must be a const or an enum: {subschema}"),
            }
            .iter()
            .map(|version| version.as_str().expect("listed version").to_owned())
            .collect::<Vec<_>>();
            listed = Some(match listed {
                None => versions,
                Some(previous) => previous
                    .into_iter()
                    .filter(|version| versions.contains(version))
                    .collect(),
            });
        }
        let listed = listed.expect("a subschema");
        assert!(!listed.is_empty(), "{name}: no version is listed");
        let subschema = serde_json::json!({ "allOf": subschemas });
        let (major, minor, patch) = listed
            .iter()
            .map(|version| {
                let parts = version
                    .split('.')
                    .map(|part| part.parse::<u64>().expect("numeric part"))
                    .collect::<Vec<_>>();
                (parts[0], parts[1], parts[2])
            })
            .max()
            .expect("a listed version");
        assert!(
            reader("99.0.0").is_err_and(|error| rejects_version(&error, "99.0.0")),
            "{name}: the probe does not reach the version check"
        );
        let validator = jsonschema::validator_for(&subschema).expect("schema_version compiles");
        let mut candidates = listed.clone();
        candidates.extend([
            format!("{major}.{}.0", minor + 1),
            format!("{major}.{minor}.{}", patch + 1),
            format!("{}.0.0", major + 1),
        ]);
        for version in candidates {
            let accepted = match reader(&version) {
                Ok(()) => true,
                Err(error) => !rejects_version(&error, &version),
            };
            let in_schema = validator.is_valid(&Value::from(version.as_str()));
            assert_eq!(in_schema, listed.contains(&version), "{name}: {version}");
            assert_eq!(
                accepted,
                in_schema,
                "{name}: {version}: {:?}",
                reader(&version)
            );
        }
    }
}

/// A `1.0.0` test plan of the `kernel` golden (`ShoppingCart`), in the shape
/// `fslc testplan` prints, of one case.
fn embedded_plan() -> Value {
    let state = serde_json::json!({"stock": {"0": 0}, "cart": {"0": {"kind": "none"}}});
    serde_json::json!({
        "$schema": "https://fsl.dev/schemas/fslc/kernel/test-plan.v1.schema.json",
        "schema_version": "1.0.0",
        "kernel_schema_version": "1.0.0",
        "result": "testplan",
        "spec": "ShoppingCart",
        "depth": 1,
        "initial": state,
        "formal_result": "not_run",
        "assurance_effect": "none",
        "oracle": {"producer": "fslc conformance", "evaluator_reimplemented": false},
        "selection_coverage": {"vectors_available": 2, "vectors_selected": 1, "uncovered": ["v1"]},
        "do_not_assume": [
            "not proof of implementation correctness",
            "not exhaustive beyond the declared depth and finite scope",
            "selection coverage is not completeness",
            "does not replace verify, induction, replay, or refinement"
        ],
        "layer_selection": {"requirement": "same layer"},
        "cases": [{
            "name": "accept_checkout",
            "setup": [],
            "target": {"action": "checkout", "params": {"u": 0}, "expected": state},
            "expected": {"outcome_kind": "ok", "state": state},
            "source_vector": {"state": "s0", "action": {"name": "checkout", "params": {"u": 0}}}
        }],
        "fsl": "1.0"
    })
}

fn test_plan_validator() -> jsonschema::Validator {
    jsonschema::validator_for(&schema("test-plan.v1.schema.json"))
        .expect("test-plan schema compiles")
}

/// `testgen-input.v1` embeds only a `1.0.0` test plan (ymm-oss/fsl#2093). A
/// golden input that embeds a valid `1.1.0` plan, the plan of a focus, is
/// rejected by the schema at `/test_plan/schema_version`, and by the reader
/// (which, as fsl's embedded check, refuses the root field `focus` before it
/// reaches the version); the same golden with the `1.0.0` plan is accepted by
/// both.
#[test]
fn a_golden_input_embedding_a_focused_plan_is_rejected() {
    let validator = validator();
    let golden = cases()
        .into_iter()
        .find(|case| case.name == "kernel")
        .expect("kernel case")
        .document();

    let mut unfocused = golden.clone();
    unfocused["test_plan"] = embedded_plan();
    assert_eq!(schema_errors(&validator, &unfocused), Vec::<String>::new());
    assert!(fsl_testgen_core::TestgenInput::from_document(&unfocused).is_ok());

    let mut plan = embedded_plan();
    plan["schema_version"] = Value::from("1.1.0");
    plan["focus"] =
        serde_json::json!({"actions": ["checkout"], "requirements": [], "fallback": null});
    plan["selection_coverage"]["excluded_by_focus"] = Value::from(1);
    plan["do_not_assume"]
        .as_array_mut()
        .expect("do_not_assume")
        .push(Value::from(
            "a focused plan does not check the actions outside focus.actions",
        ));
    // A plan `fslc testplan --focus-action checkout` may print.
    assert_eq!(
        test_plan_validator()
            .iter_errors(&plan)
            .map(|error| error.to_string())
            .collect::<Vec<_>>(),
        Vec::<String>::new()
    );
    let mut focused = golden;
    focused["test_plan"] = plan;
    let errors = schema_errors(&validator, &focused);
    assert!(
        errors
            .iter()
            .any(|error| error.starts_with("/test_plan/schema_version: ")),
        "{errors:?}"
    );
    assert_eq!(
        fsl_testgen_core::TestgenInput::from_document(&focused).err(),
        Some("unknown test-plan field 'focus'".to_owned())
    );
}

/// The schema closes `selection_coverage` of an embedded plan where the
/// reader does: a key besides `vectors_available`, `vectors_selected` and
/// `uncovered` is rejected by both.
#[test]
fn an_extra_selection_coverage_field_is_rejected_by_schema_and_reader() {
    let validator = validator();
    let golden = cases()
        .into_iter()
        .find(|case| case.name == "kernel")
        .expect("kernel case")
        .document();
    let mut unchanged = golden.clone();
    unchanged["test_plan"] = embedded_plan();
    assert_eq!(schema_errors(&validator, &unchanged), Vec::<String>::new());
    for key in ["excluded_by_focus", "surprise"] {
        let mut document = golden.clone();
        document["test_plan"] = embedded_plan();
        document["test_plan"]["selection_coverage"][key] = Value::from(0);
        let errors = schema_errors(&validator, &document);
        assert!(
            !errors.is_empty()
                && errors
                    .iter()
                    .all(|error| error.starts_with("/test_plan/selection_coverage")),
            "{key}: {errors:?}"
        );
        assert_eq!(
            fsl_testgen_core::TestgenInput::from_document(&document).err(),
            Some(format!(
                "unknown test-plan selection_coverage field '{key}'"
            ))
        );
    }
}
