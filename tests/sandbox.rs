use e1647::sandbox::{
    MAX_BUNDLE_FILES, MAX_BUNDLE_PATH_BYTES, MAX_RESULT_BYTES, MAX_SOURCE_BYTES, Operation,
    Response, decode_bundle, evaluate, evaluate_bundle, evaluate_encoded_bundle,
};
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
fn coverage_json_lists_multi_interval_bucket_parts() {
    let result = evaluate(
        include_str!("fixtures/coverage-ranges/multi-interval.e"),
        Operation::Run,
        1,
    );
    assert!(result.ok(), "{:?}", result.diagnostics);
    let json = result.to_json();
    assert!(
        json.contains(r#""lo":"7","hi":"10","label":"[7, 9..10]","hits":"4","goal":"2","excluded":false,"intervals":[{"lo":"7","hi":"7"},{"lo":"9","hi":"10"}]"#),
        "{json}"
    );
    // Single-interval buckets keep the previous shape.
    assert!(json.contains(
        r#""lo":"11","hi":"14","label":"merged","hits":"1","goal":"1","excluded":false}"#
    ));
    // A multi-interval real bucket lists its closed real parts (COV-13).
    let real = evaluate(
        include_str!("fixtures/coverage-ranges/multi-interval-real.e"),
        Operation::Run,
        1,
    );
    assert!(real.ok(), "{:?}", real.diagnostics);
    let json = real.to_json();
    assert!(
        json.contains(r#""lo":"3","hi":"6","label":"three_to_four_or_six","hits":"2","goal":"2","excluded":false,"upperInclusive":true,"intervals":[{"lo":"3","hi":"4"},{"lo":"6","hi":"6"}]"#),
        "{json}"
    );
    assert!(
        json.contains(r#""lo":"8","hi":"8.5","label":"8..<8.5","hits":"1","goal":"1","excluded":false,"upperInclusive":false}"#),
        "{json}"
    );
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
        bundle: None,
    };
    let json = response.to_json();
    assert!(json.contains("\"code\":\"result_limit\""), "{json}");
    assert!(json.len() < MAX_RESULT_BYTES);
}

// WEB-01: in-memory source bundles resolve imports only against bundle keys.

fn bundle_fixture() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/wasm-api/bundle");
    ["main.e", "lib.e", "helper.e"]
        .iter()
        .map(|name| {
            (
                (*name).to_owned(),
                fs::read_to_string(root.join(name)).unwrap(),
            )
        })
        .collect()
}

fn as_refs(files: &[(String, String)]) -> Vec<(&str, &str)> {
    files
        .iter()
        .map(|(path, source)| (path.as_str(), source.as_str()))
        .collect()
}

fn encode(entry: usize, files: &[(&str, &str)]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend((files.len() as u32).to_le_bytes());
    bytes.extend((entry as u32).to_le_bytes());
    for (path, source) in files {
        bytes.extend((path.len() as u32).to_le_bytes());
        bytes.extend((source.len() as u32).to_le_bytes());
        bytes.extend(path.as_bytes());
        bytes.extend(source.as_bytes());
    }
    bytes
}

#[test]
fn bundles_match_the_native_cli_and_ignore_file_order() {
    let files = bundle_fixture();
    let response = evaluate_bundle("main.e", &as_refs(&files), Operation::Run, 1);
    assert!(
        response.ok(),
        "{:?} {:?}",
        response.diagnostics,
        response.error
    );
    let expected = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/wasm-api/bundle/main.out"),
    )
    .unwrap();
    assert_eq!(response.output, expected);
    let bundle = response.bundle.as_ref().unwrap();
    // helper is imported from a when member of lib and again by main; it
    // loads once, before lib.
    assert_eq!(bundle.files, ["helper.e", "lib.e", "main.e"]);
    let json = response.to_json();
    assert!(
        json.ends_with(r#","error":null,"entry":"main.e","files":["helper.e","lib.e","main.e"]}"#),
        "{json}"
    );

    let mut reversed = files.clone();
    reversed.reverse();
    assert_eq!(
        evaluate_bundle("main.e", &as_refs(&reversed), Operation::Run, 1).to_json(),
        json
    );

    // The native CLI resolves the same files from disk with the same loader.
    let native = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
        .arg("run")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/wasm-api/bundle/main.e"))
        .output()
        .unwrap();
    assert!(native.status.success());
    assert_eq!(String::from_utf8_lossy(&native.stdout), expected);

    // Nested entries resolve beside themselves.
    let nested: Vec<(String, String)> = files
        .iter()
        .map(|(path, source)| (format!("src/{path}"), source.clone()))
        .collect();
    let response = evaluate_bundle("src/main.e", &as_refs(&nested), Operation::Run, 1);
    assert!(response.ok(), "{:?}", response.diagnostics);
    assert_eq!(
        response.bundle.unwrap().files,
        ["src/helper.e", "src/lib.e", "src/main.e"]
    );
}

#[test]
fn bundle_paths_cannot_escape_the_bundle() {
    for path in [
        "",
        "/main.e",
        "../main.e",
        "a/../main.e",
        "./main.e",
        "a//main.e",
        "a/",
        "a\\main.e",
        "C:main.e",
        "a/\nmain.e",
    ] {
        let response = evaluate_bundle(path, &[(path, "")], Operation::Parse, 1);
        assert_eq!(response.error.unwrap().0, "invalid_path", "{path:?}");
        assert!(response.bundle.is_none());
    }
    let long = "a".repeat(MAX_BUNDLE_PATH_BYTES + 1);
    assert_eq!(
        evaluate_bundle(&long, &[(&long, "")], Operation::Parse, 1)
            .error
            .unwrap()
            .0,
        "invalid_path"
    );
    // An import in src/main.e only sees src/ keys; a root lib.e is not a
    // parent-directory fallback.
    let response = evaluate_bundle(
        "src/main.e",
        &[("src/main.e", "import lib;"), ("lib.e", "struct s {};")],
        Operation::Parse,
        1,
    );
    assert_eq!(response.diagnostics.len(), 1);
    assert_eq!(response.diagnostics[0].code, "E0205");
    let json = response.to_json();
    assert!(
        json.contains(r#""message":"no file found for imported module 'lib'","start":{"byte":0,"line":1,"column":1},"end":{"byte":11,"line":1,"column":12},"file":"src/main.e"}"#),
        "{json}"
    );
    assert!(json.contains(r#""entry":"src/main.e","files":["src/main.e"]"#));
}

#[test]
fn bundle_cycles_quotas_and_identity_errors_are_explicit() {
    let response = evaluate_bundle(
        "a.e",
        &[("a.e", "import b;"), ("b.e", "\nimport a;")],
        Operation::Run,
        1,
    );
    assert_eq!(response.diagnostics[0].code, "E0226");
    assert_eq!(
        response.diagnostics[0].message,
        "cyclic import of module 'a' is not supported: a.e -> b.e -> a.e"
    );
    let json = response.to_json();
    assert!(
        json.contains(r#""line":2,"column":10},"file":"b.e"}"#),
        "{json}"
    );
    assert!(!response.ok());

    let big = "x".repeat(MAX_SOURCE_BYTES);
    let codes = |entry: &str, files: &[(&str, &str)]| {
        evaluate_bundle(entry, files, Operation::Parse, 1)
            .error
            .map(|(code, _)| code)
    };
    assert_eq!(
        codes("a.e", &[("a.e", ""), ("b.e", &big)]),
        Some("input_limit")
    );
    assert_eq!(
        codes("a.e", &[("a.e", ""), ("a.e", "")]),
        Some("duplicate_path")
    );
    assert_eq!(codes("c.e", &[("a.e", "")]), Some("missing_entry"));
    let many: Vec<String> = (0..=MAX_BUNDLE_FILES).map(|i| format!("f{i}.e")).collect();
    let many: Vec<(&str, &str)> = many.iter().map(|path| (path.as_str(), "")).collect();
    assert_eq!(codes("f0.e", &many), Some("bundle_limit"));
    assert_eq!(codes("f0.e", &many[..MAX_BUNDLE_FILES]), None);
    // Unreferenced bundle files are not loaded.
    let response = evaluate_bundle(
        "a.e",
        &[("a.e", ""), ("b.e", "struct {")],
        Operation::Run,
        1,
    );
    assert!(response.ok(), "{:?}", response.diagnostics);
    assert_eq!(response.bundle.unwrap().files, ["a.e"]);
}

#[test]
fn single_source_requests_still_reject_imports() {
    for source in [
        "import lib;",
        "struct s { k: [A, B]; when A s { import lib; }; };",
    ] {
        let response = evaluate(source, Operation::Run, 1);
        assert_eq!(response.error.unwrap().0, "unsupported_import", "{source}");
        assert!(response.bundle.is_none());
        assert!(!response.to_json().contains("\"files\""));
    }
}

#[test]
fn encoded_bundles_are_bounds_checked() {
    let files = bundle_fixture();
    let refs = as_refs(&files);
    let bytes = encode(0, &refs);
    let (entry, decoded) = decode_bundle(&bytes).unwrap();
    assert_eq!(entry, "main.e");
    assert_eq!(decoded, refs);
    assert_eq!(
        evaluate_encoded_bundle(&bytes, Operation::Run, 1),
        evaluate_bundle("main.e", &refs, Operation::Run, 1).to_json()
    );
    let error = |bytes: &[u8]| decode_bundle(bytes).unwrap_err().0;
    assert_eq!(error(&bytes[..bytes.len() - 1]), "invalid_bundle");
    assert_eq!(error(&[bytes.as_slice(), &[0]].concat()), "invalid_bundle");
    assert_eq!(error(&encode(3, &refs)), "invalid_bundle");
    assert_eq!(error(&encode(0, &[])), "invalid_bundle");
    assert_eq!(error(&[]), "invalid_bundle");
    let mut huge = encode(0, &[("a.e", "")]);
    huge[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(error(&huge), "invalid_bundle");
    let mut count = encode(0, &[("a.e", "")]);
    count[..4].copy_from_slice(&65u32.to_le_bytes());
    assert_eq!(error(&count), "bundle_limit");
    let mut utf8 = encode(0, &[("a.e", "x")]);
    let last = utf8.len() - 1;
    utf8[last] = 0xff;
    assert_eq!(error(&utf8), "invalid_utf8");
    assert!(
        evaluate_encoded_bundle(&utf8, Operation::Run, 1).contains("\"code\":\"invalid_utf8\"")
    );
}

#[test]
fn native_cli_reports_cyclic_imports_instead_of_recursing() {
    let dir = std::env::temp_dir().join(format!("e1647-import-cycle-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.e"), "import b;\n").unwrap();
    fs::write(dir.join("b.e"), "import a;\n").unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
        .arg("parse")
        .arg(dir.join("a.e"))
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&dir);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("error[E0226]: cyclic import of module 'a' is not supported"),
        "{stderr}"
    );
}
