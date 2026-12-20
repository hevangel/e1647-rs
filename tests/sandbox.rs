use e1647::sandbox::{MAX_RESULT_BYTES, Operation, Response, evaluate};
use std::{fs, path::Path};

#[test]
fn native_evaluate_is_a_synchronous_trusted_host_api() {
    let result = evaluate(
        "extend sys { run() is also { out(\"native\\n\"); } };",
        Operation::Run,
        7,
    );
    assert!(result.ok(), "{:?}", result.diagnostics);
    assert_eq!(result.operation, Operation::Run);
    assert_eq!(result.seed, 7);
    assert_eq!(result.output, "native\n");
}

#[test]
fn browser_sources_share_native_pipeline_results() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/wasm-api");
    for name in [
        "run",
        "coverage",
        "derived-unbucketed",
        "type-error",
        "dut-error",
        "import",
    ] {
        let path = root.join(format!("{name}.e"));
        let result = evaluate(
            &fs::read_to_string(&path).unwrap(),
            Operation::Run,
            u64::MAX,
        );
        let expected = if let Some((code, _)) = result.error {
            format!("{code}\n")
        } else if !result.diagnostics.is_empty() {
            result
                .diagnostics
                .iter()
                .map(|d| format!("{}\n", d.render()))
                .collect()
        } else if result.dut_errors != 0 {
            format!("DUT errors: {}\n", result.dut_errors)
        } else {
            "OK\n".to_owned()
        };
        assert_eq!(
            expected,
            fs::read_to_string(path.with_extension("expected")).unwrap(),
            "{name}"
        );
        if result.ok() {
            assert_eq!(
                result.output,
                fs::read_to_string(path.with_extension("out")).unwrap(),
                "{name}"
            );
        } else {
            assert!(!result.to_json().contains("\"ok\":true"));
        }
        if name == "coverage" {
            let group = result
                .coverage
                .iter()
                .flat_map(|t| &t.groups)
                .find(|g| g.name == "cg")
                .unwrap();
            assert_eq!(group.samples, 2);
            assert_eq!(
                group.items[0]
                    .buckets
                    .iter()
                    .map(|b| b.hits)
                    .collect::<Vec<_>>(),
                [1, 1]
            );
        }
    }
}

#[test]
fn coverage_json_preserves_real_bucket_bounds() {
    let source = include_str!("fixtures/coverage-ranges/real.e");
    let result = evaluate(source, Operation::Run, 1);
    assert!(result.ok(), "{:?}", result.diagnostics);
    assert!(
        result
            .to_json()
            .contains(r#""lo":"-0.5","hi":"0.25","label":"-0.5..0.25","hits":"2""#)
    );
    let subdivided = evaluate(
        include_str!("fixtures/coverage-ranges/real-subdivision.e"),
        Operation::Run,
        1,
    );
    assert!(subdivided.ok(), "{:?}", subdivided.diagnostics);
    let json = subdivided.to_json();
    assert!(json.contains(r#""lo":"0","hi":"0.25","label":"0..<0.25","hits":"1","goal":"2","excluded":false,"upperInclusive":false"#));
    assert!(json.contains(r#""lo":"0.5","hi":"0.6","label":"0.5..0.6","hits":"2","goal":"2","excluded":false,"upperInclusive":true"#));
}

#[test]
fn derived_coverage_json_preserves_native_report_data() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    for name in [
        "coverage-graphs/cross-transition",
        "coverage-graphs/duplicate-labels",
        "coverage-graphs/empty-unbounded",
        "coverage-graphs/all-masked",
        "coverage-graphs/constant-names",
        "coverage-graphs/escaped-range-label",
        "coverage-graphs/named-constants",
        "wasm-api/derived-unbucketed",
    ] {
        let path = root.join(name);
        let response = evaluate(
            &fs::read_to_string(path.with_extension("e")).unwrap(),
            Operation::Run,
            u64::MAX,
        );
        assert!(response.ok(), "{name}: {:?}", response.diagnostics);
        let coverage = fs::read_to_string(path.with_extension("browser.json")).unwrap();
        let expected = format!(
            "{{\"version\":1,\"operation\":\"run\",\"seed\":\"18446744073709551615\",\"ok\":true,\"output\":\"\",\"diagnostics\":[],\"dutErrors\":0,\"coverage\":{},\"error\":null}}",
            coverage.trim()
        );
        assert_eq!(response.to_json(), expected, "{name}");
    }
}

#[test]
fn oversized_output_is_rejected_before_envelope_assembly() {
    let response = Response {
        operation: Operation::Run,
        seed: 0,
        diagnostics: Vec::new(),
        output: "x".repeat(MAX_RESULT_BYTES + 1),
        coverage: Vec::new(),
        dut_errors: 0,
        error: None,
    };
    let json = response.to_json();
    assert!(json.contains("\"code\":\"result_limit\""), "{json}");
    assert!(json.len() < MAX_RESULT_BYTES);
}
