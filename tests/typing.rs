use std::fs;
use std::path::Path;

#[test]
fn tick_literal_language_fixtures_match_expected() {
    check_fixture_directory("fixtures/tick-literals");
}

#[test]
fn hdl_path_language_fixtures_match_expected() {
    check_fixture_directory("fixtures/hdl-paths");
}

#[test]
fn tick_qualifiers_and_based_literals_execute_together() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tick-literals");
    for command in ["elab", "run"] {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg(command)
            .arg(root.join("errors.e"))
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(
            String::from_utf8_lossy(&result.stderr).contains("E0220"),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
        .arg("run")
        .arg(root.join("runtime.e"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        fs::read_to_string(root.join("runtime.out"))
            .unwrap()
            .trim_end()
    );
}

#[test]
fn method_extension_contract_fixtures_match_expected() {
    check_fixture_directory("fixtures/method-extension-contracts");
}

#[test]
fn method_extension_contract_errors_are_rejected_and_omissions_execute() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/method-extension-contracts");
    for command in ["elab", "run"] {
        for name in [
            "mismatch",
            "conditional",
            "template",
            "template-reversed",
            "ranges",
        ] {
            let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
                .arg(command)
                .arg(root.join(format!("{name}.e")))
                .output()
                .unwrap();
            assert!(!result.status.success(), "{command} accepted {name}");
            assert!(
                String::from_utf8_lossy(&result.stderr).contains("E0225"),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
        }
    }
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
        .arg("run")
        .arg(root.join("runtime.e"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        fs::read_to_string(root.join("runtime.out"))
            .unwrap()
            .trim_end()
    );
}

#[test]
fn interface_implementation_signature_fixtures_match_expected() {
    check_fixture_directory("fixtures/interface-signatures");
}

#[test]
fn interface_contract_errors_are_static_but_missing_methods_remain_runtime() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/interface-signatures");
    for command in ["parse", "elab", "run"] {
        for name in ["mismatch", "composition", "widths", "ranges"] {
            let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
                .arg(command)
                .arg(root.join(format!("{name}.e")))
                .output()
                .unwrap();
            assert!(!result.status.success(), "{command} accepted {name}");
            assert!(String::from_utf8_lossy(&result.stderr).contains("E0311"));
        }
    }
    for name in ["runtime", "missing"] {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg("run")
            .arg(root.join(format!("{name}.e")))
            .output()
            .unwrap();
        if name == "runtime" {
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            assert_eq!(
                String::from_utf8(result.stdout).unwrap(),
                fs::read_to_string(root.join("runtime.out"))
                    .unwrap()
                    .trim_end()
            );
        } else {
            assert!(!result.status.success());
            assert!(
                String::from_utf8_lossy(&result.stderr).contains("E0414"),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
        }
    }
}

#[test]
fn type_expression_fixture_diagnostics_match_expected() {
    check_fixture_directory("fixtures/typing-type-expressions");
}

#[test]
fn type_expression_errors_are_rejected_and_valid_scopes_execute() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typing-type-expressions");
    for command in ["elab", "run"] {
        for name in ["annotations", "values", "unresolved", "binding-isolation"] {
            let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
                .arg(command)
                .arg(root.join(format!("{name}.e")))
                .output()
                .unwrap();
            assert!(!result.status.success(), "{command} accepted {name}");
            let stderr = String::from_utf8_lossy(&result.stderr);
            assert!(
                stderr.contains(if name == "unresolved" {
                    "E0208"
                } else {
                    "E022"
                }),
                "{command} {name}: {stderr}"
            );
        }
    }
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
        .arg("run")
        .arg(root.join("runtime.e"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        fs::read_to_string(root.join("runtime.out"))
            .unwrap()
            .trim_end()
    );
}

#[test]
fn conditional_binding_fixture_diagnostics_match_expected() {
    check_fixture_directory("fixtures/typing-bindings");
}

#[test]
fn conditional_bindings_reject_known_errors_and_execute_valid_guards() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typing-bindings");
    for command in ["elab", "run"] {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg(command)
            .arg(root.join("guards.e"))
            .output()
            .unwrap();
        assert!(
            !result.status.success(),
            "{command} accepted guarded type errors"
        );
        assert!(String::from_utf8_lossy(&result.stderr).contains("E0220"));
    }
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
        .arg("run")
        .arg(root.join("runtime.e"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        fs::read_to_string(root.join("runtime.out"))
            .unwrap()
            .trim_end()
    );
}

/// Golden diagnostic fixtures for the conservative type check: every
/// `tests/fixtures-type/*.e` must produce exactly the diagnostics
/// listed in its `.expected` file (empty input expected is written as
/// `OK`) through the full `parse → elaborate → typing::check_types`
/// pipeline — the same stages the CLI's `run`/`elab` commands apply.
/// This is the byte-exact contract for the E0220–E0223 family; the
/// `tests/fixtures/` harness above covers the parser's own contract.
#[test]
fn membership_type_fixture_diagnostics_match_expected() {
    check_fixture_directory("fixtures/typing-membership");
}

#[test]
fn list_containment_matches_exhaustive_histogram_oracle() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typing-membership/oracle.e");
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
        .arg("run")
        .arg(fixture)
        .output()
        .expect("CLI starts");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        "225 containment cases passed"
    );
}

#[test]
fn membership_errors_are_rejected_and_valid_containment_executes() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typing-membership");
    for command in ["elab", "run"] {
        for file in [
            "indexes.e",
            "list-kinds.e",
            "containers.e",
            "sets.e",
            "known-results.e",
        ] {
            let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
                .arg(command)
                .arg(directory.join(file))
                .output()
                .expect("CLI starts");
            assert!(!result.status.success(), "{command} accepted {file}");
            assert!(String::from_utf8_lossy(&result.stderr).contains("error[E0223]"));
        }
    }
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
        .arg("run")
        .arg(directory.join("runtime.e"))
        .output()
        .expect("CLI starts");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        "membership checks passed"
    );
}

#[test]
fn membership_does_not_leak_its_boolean_result_context() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typing-membership");
    let source = fs::read_to_string(directory.join("hint-boundary.e")).unwrap();
    let parsed = e1647::parser::parse(&source);
    assert!(parsed.diagnostics.is_empty());
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(elaborated.diagnostics.is_empty());
    let result = e1647::interp::run(&elaborated, 1);
    let actual = result
        .diagnostics
        .iter()
        .map(|d| format!("{}\n", d.render()))
        .collect::<String>();
    assert_eq!(
        actual,
        fs::read_to_string(directory.join("hint-boundary.run.expected")).unwrap()
    );
}

#[test]
fn type_fixture_diagnostics_match_expected() {
    check_fixture_directory("fixtures-type");
}

#[test]
fn coverage_type_fixture_diagnostics_match_expected() {
    check_fixture_directory("fixtures/typing-coverage");
}

#[test]
fn coverage_option_type_fixture_diagnostics_match_expected() {
    check_fixture_directory("fixtures/typing-coverage-options");
}

#[test]
fn coverage_options_are_checked_by_the_cli_and_valid_scopes_execute() {
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typing-coverage-options");
    for command in ["elab", "run"] {
        for (fixture, diagnostic) in [
            ("boolean-values.e", "error[E0220]: coverage when"),
            (
                "unsupported-options.e",
                "error[E0224]: unsupported coverage",
            ),
        ] {
            let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
                .arg(command)
                .arg(directory.join(fixture))
                .output()
                .expect("CLI starts");
            assert!(!result.status.success(), "{command} accepted {fixture}");
            assert!(String::from_utf8_lossy(&result.stderr).contains(diagnostic));
        }
    }
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
        .arg("run")
        .arg(directory.join("runtime.e"))
        .output()
        .expect("CLI starts");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        "scope checks passed"
    );
}

#[test]
fn traversal_type_fixture_diagnostics_match_expected() {
    check_fixture_directory("fixtures/typing-traversal");
}

#[test]
fn traversal_errors_are_rejected_by_cli_and_valid_scopes_execute() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typing-traversal");
    for command in ["elab", "run"] {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg(command)
            .arg(directory.join("expression-children.e"))
            .output()
            .expect("CLI starts");
        assert!(
            !result.status.success(),
            "{command} accepted hidden operand errors"
        );
        assert!(String::from_utf8_lossy(&result.stderr).contains("error[E0223]"));
    }
    for (file, expected) in [
        ("runtime.e", "traversal scopes passed"),
        ("define-precedence.e", "define scopes passed"),
    ] {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg("run")
            .arg(directory.join(file))
            .output()
            .expect("CLI starts");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(String::from_utf8(result.stdout).unwrap(), expected);
    }
}

#[test]
fn static_type_fixture_diagnostics_match_expected() {
    check_fixture_directory("fixtures/typing-static");
}

#[test]
fn static_type_errors_are_rejected_by_cli_and_valid_scopes_execute() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typing-static");
    for command in ["elab", "run"] {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg(command)
            .arg(directory.join("qualified-fields.e"))
            .output()
            .expect("CLI starts");
        assert!(
            !result.status.success(),
            "{command} accepted static field mismatches"
        );
        assert!(String::from_utf8_lossy(&result.stderr).contains("error[E0220]"));
    }
    for (file, expected) in [
        ("runtime.e", "static scopes passed"),
        ("alias-defaults.e", "alias defaults passed"),
    ] {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg("run")
            .arg(directory.join(file))
            .output()
            .expect("CLI starts");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(String::from_utf8(result.stdout).unwrap(), expected);
    }
}

#[test]
fn alias_defaults_have_a_bounded_runtime_diagnostic() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typing-static");
    for name in ["alias-cycle", "alias-depth-ok", "alias-depth-overflow"] {
        let source = fs::read_to_string(directory.join(format!("{name}.e"))).unwrap();
        let parsed = e1647::parser::parse(&source);
        assert!(parsed.diagnostics.is_empty());
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        assert!(elaborated.diagnostics.is_empty());
        let result = e1647::interp::run(&elaborated, 1);
        let actual = if result.diagnostics.is_empty() {
            "OK\n".to_owned()
        } else {
            result
                .diagnostics
                .iter()
                .map(|d| format!("{}\n", d.render()))
                .collect()
        };
        assert_eq!(
            actual,
            fs::read_to_string(directory.join(format!("{name}.run.expected"))).unwrap(),
            "{name}"
        );
    }
}

#[test]
fn contextual_type_fixture_diagnostics_match_expected() {
    check_fixture_directory("fixtures/typing-context");
}

#[test]
fn contextual_errors_are_rejected_by_cli_and_valid_scopes_execute() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typing-context");
    for command in ["elab", "run"] {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg(command)
            .arg(directory.join("evaluate-contexts.e"))
            .output()
            .expect("CLI starts");
        assert!(
            !result.status.success(),
            "{command} accepted contextual mismatches"
        );
        assert!(String::from_utf8_lossy(&result.stderr).contains("error[E0220]"));
    }
    for (file, expected) in [
        ("runtime.e", "context scopes passed"),
        ("tcm-runtime.e", "suspended contexts passed"),
        ("field-runtime.e", "field contexts passed"),
        ("extension-runtime.e", "extension contexts passed"),
    ] {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg("run")
            .arg(directory.join(file))
            .output()
            .expect("CLI starts");
        assert!(
            result.status.success(),
            "{file}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(String::from_utf8(result.stdout).unwrap(), expected);
    }
}

#[test]
fn missing_context_runtime_diagnostics_match_expected() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typing-context");
    for name in [
        "missing-context",
        "body-boundary",
        "builtin-boundary",
        "cyclic-value-context",
        "init-boundary",
    ] {
        let source = fs::read_to_string(directory.join(format!("{name}.e"))).unwrap();
        let parsed = e1647::parser::parse(&source);
        assert!(
            parsed.diagnostics.is_empty(),
            "{name}: {:?}",
            parsed.diagnostics
        );
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        assert!(
            elaborated.diagnostics.is_empty(),
            "{name}: {:?}",
            elaborated.diagnostics
        );
        let result = e1647::interp::run(&elaborated, 1);
        let actual = result
            .diagnostics
            .iter()
            .map(|d| format!("{}\n", d.render()))
            .collect::<String>();
        assert_eq!(
            actual,
            fs::read_to_string(directory.join(format!("{name}.run.expected"))).unwrap(),
            "{name}"
        );
    }
}

#[test]
fn inferred_local_fixture_diagnostics_match_expected() {
    check_fixture_directory("fixtures/typing-inference");
}

#[test]
fn inferred_locals_are_checked_by_the_cli_and_valid_programs_execute() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typing-inference");
    for command in ["elab", "run"] {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg(command)
            .arg(directory.join("locals.e"))
            .output()
            .expect("CLI starts");
        assert!(
            !result.status.success(),
            "{command} accepted definite mismatches"
        );
        assert!(String::from_utf8_lossy(&result.stderr).contains("error[E0220]: assignment"));
    }
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_e1647"))
        .arg("run")
        .arg(directory.join("runtime.e"))
        .output()
        .expect("CLI starts");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        fs::read_to_string(directory.join("runtime.out")).unwrap()
    );
}

#[test]
fn list_extrema_type_fixture_diagnostics_match_expected() {
    check_fixture_directory("fixtures/typing-list-extrema");
}

#[test]
fn list_query_type_fixture_diagnostics_match_expected() {
    check_fixture_directory("fixtures/typing-list-queries");
}

fn check_fixture_directory(directory: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(directory);
    let mut entries: Vec<_> = fs::read_dir(&dir)
        .expect("type fixtures directory exists")
        .collect::<Result<_, _>>()
        .expect("type fixtures directory is readable");
    entries.sort_by_key(|entry| entry.file_name());
    let mut checked = 0usize;
    let mut failures = Vec::new();
    for entry in entries {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("e") {
            continue;
        }
        let expected_path = path.with_extension("expected");
        let expected = fs::read_to_string(&expected_path)
            .unwrap_or_else(|_| panic!("missing expected file for {}", path.display()));
        let source = fs::read_to_string(&path).expect("fixture is readable");
        let parsed = e1647::parser::parse(&source);
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        let mut diagnostics = parsed.diagnostics;
        diagnostics.extend(e1647::typing::check_types(&elaborated));
        diagnostics.extend(elaborated.diagnostics);
        let mut actual = String::new();
        if diagnostics.is_empty() {
            actual.push_str("OK\n");
        } else {
            for diagnostic in &diagnostics {
                actual.push_str(&diagnostic.render());
                actual.push('\n');
            }
        }
        checked += 1;
        if actual != expected {
            failures.push(format!(
                "--- {} (relative: tests/{directory}/{})\nexpected:\n{}actual:\n{}",
                path.display(),
                path.file_name().and_then(|n| n.to_str()).unwrap_or("?"),
                expected,
                actual
            ));
        }
    }
    assert!(checked > 0, "no type fixtures were found");
    assert!(
        failures.is_empty(),
        "{} type fixture(s) mismatched:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The fail-open contract: a body the checker cannot pin down must not
/// produce diagnostics. Unknown locals, template types, casts, `table`
/// receivers and `when`-guarded members all stay silent — and the
/// newly-walked surfaces (constraints, when views, on bodies) accept
/// their legitimate shapes: when-view siblings, determinant references,
/// the predefined any-instance members.
#[test]
fn uncertain_constructs_stay_silent() {
    let source = "\
struct base_s {\n    common: uint;\n};\n\
struct derived_s like base_s {\n    extra: list of uint;\n};\n\
interface shape_i {\n    area(): real;\n};\n\
struct impl_s implementing shape_i {\n    area(): real is { return 1.0; };\n};\n\
type colors: [red, green, blue];\n\
template box_t of (T: type) {\n    item: T;\n};\n\
struct whened_s {\n    kind: colors;\n    tone: uint;\n    event ev_reset;\n    when red'kind {\n        depth: uint;\n        show() is {\n            // The when view's own fields and the base's fields resolve.\n            tone = depth + 1;\n        };\n    };\n    on ev_reset {\n        tone = 0;\n    };\n};\n\
extend sys {\n    ev_reset: event;\n    run() is also {\n        // Enumerals coerce to ints.\n        var c: colors = red;\n        var n: int = c + 1;\n\
        // NULL unifies with object kinds.\n        var d: derived_s;\n        d = NULL;\n\
        // The like chain accepts the derived value in the base slot.\n        var b: base_s = new derived_s;\n\
        // An interface-typed slot takes the implementing struct.\n        var s: shape_i = new impl_s;\n\
        // A when-only member is conditionally present: silent.\n        var w: whened_s;\n        var t: uint = w.tone;\n\
        // The predefined any-instance members are not declared per type.\n        me.get_children();\n        var p: string = me.hdl_path();\n\
        // Template instances, untyped vars and unknown routines.\n        var boxed: box_t of (uint) = new box_t of (uint);\n        var mystery = unknown_thing(\"arg\");\n\
        print n, t, p, boxed, mystery;\n    };\n};\n";
    let parsed = e1647::parser::parse(source);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    let type_diagnostics = e1647::typing::check_types(&elaborated);
    assert!(
        type_diagnostics.is_empty(),
        "the checker must stay silent on the uncertain subset: {:?}",
        type_diagnostics
            .iter()
            .map(|d| d.render())
            .collect::<Vec<_>>()
    );
}

#[test]
fn list_aggregate_crc_arguments_and_defines_report_definite_type_mismatches() {
    let parsed = e1647::parser::parse(
        r#"
        define ENABLED TRUE;
        define FLAG_ALIAS ENABLED;
        extend sys {
            run() is also {
                var numbers: list of int = {1; 2};
                var octets: list of byte = {1; 2};
                var bad_aggregate: bool = numbers.average(it + index);
                var bad_define: int = FLAG_ALIAS;
                out(octets.crc_8(FALSE, "length"));
            };
        };
    "#,
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let diagnostics = e1647::typing::check_types(&elaborated);
    assert_eq!(diagnostics.len(), 4, "{diagnostics:?}");
    assert_eq!(
        diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>(),
        ["E0220", "E0220", "E0223", "E0223"]
    );
}

#[test]
fn base_typed_receivers_allow_subtype_members_for_runtime_revalidation() {
    let source = r#"
        type mode_t: [a, b];
        struct base_s { m: mode_t; };
        struct derived_s like base_s {
            when a'm { !x: uint = 7; };
            when b'm { !y: uint = 8; };
        };
        extend sys {
            run() is also {
                var base: base_s = new derived_s;
                base.m = a;
                out(base.a'x, "\n");
                base.m = b;
                out(base.a'x, "\n");
            };
        };
    "#;
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let diagnostics = e1647::typing::check_types(&elaborated);
    assert!(
        diagnostics.is_empty(),
        "base-typed subtype members must stay runtime-checkable: {diagnostics:?}"
    );
}
