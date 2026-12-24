use std::{fs, path::Path, process::Command};

#[test]
fn integrated_execution_fixtures_pass_typing_and_native_cli() {
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/execution-integration");
    for name in [
        "qualified-when-fields",
        "live-when-types",
        "live-when-methods",
        "dynamic-when-generation-events",
        "dynamic-when-joint-rgf",
        "dynamic-when-siblings",
        "dynamic-when-coupled-fields",
        "dynamic-when-wrapped-joint",
        "dynamic-when-coupled-booleans",
        "dynamic-when-sibling-ranges",
        "dynamic-when-inherited-range",
        "dynamic-when-list-lengths",
        "dynamic-when-list-elements",
        "dynamic-when-computed-index",
        "dynamic-when-generated-index",
        "dynamic-when-conditional-index",
        "dynamic-when-generated-signed-index",
        "dynamic-when-generated-index-offset",
        "dynamic-when-generated-index-fixed-offset",
        "dynamic-when-generated-index-sum",
        "dynamic-when-generated-index-sum-fixed-offset",
        "dynamic-when-generated-index-difference",
        "dynamic-when-generated-index-fixed-difference",
        "dynamic-when-generated-index-fixed-list",
        "dynamic-when-generated-index-shifted-difference",
        "dynamic-when-index-multiple-offsets",
        "dynamic-when-three-generated-index-operands",
        "dynamic-when-generated-index-stride",
        "dynamic-when-enclosing-constraints",
        "dynamic-when-nested-sibling-keeps",
        "nested-edges",
        "entry-alias",
        "coverage-owners",
        "root-events",
        "list-aggregates",
        "keyed-list-membership",
        "predefined-list-routines",
        "flatten-and-empty-extrema",
        "crc8-list",
        "list-index-bindings",
        "signed-index-arithmetic",
        "bare-static-calls",
        "indexed-temporal-waits",
        "sequence-item-keeping",
        "template-temporal-wait",
        "template-temporal-rules",
        "template-when-views",
        "template-parameterized-base",
        "ordinary-parameterized-base",
        "real-temporal-edges",
        "nested-list-mutations",
        "list-value-contracts",
        "dynamic-when-short-circuit-index",
        "dynamic-when-compound-guard",
        "dynamic-when-generated-guard",
        "constraint-fallback",
    ] {
        let path = directory.join(format!("{name}.e"));
        let source = fs::read_to_string(&path).unwrap();
        let parsed = e1647::parser::parse(&source);
        assert!(
            parsed.diagnostics.is_empty(),
            "{name}: {:?}",
            parsed.diagnostics
        );
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        let mut diagnostics = elaborated.diagnostics.clone();
        diagnostics.extend(e1647::typing::check_types(&elaborated));
        let actual = if diagnostics.is_empty() {
            "OK\n".to_owned()
        } else {
            diagnostics
                .iter()
                .map(|d| format!("{}\n", d.render()))
                .collect()
        };
        assert_eq!(
            actual,
            fs::read_to_string(path.with_extension("expected")).unwrap(),
            "{name}"
        );
        let result = Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg("run")
            .arg(&path)
            .output()
            .expect("CLI starts");
        assert!(
            result.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            String::from_utf8(result.stdout).unwrap(),
            fs::read_to_string(path.with_extension("out")).unwrap(),
            "{name}"
        );
    }
}

#[test]
fn dynamic_subtype_port_drives_coverage_and_rule_lifetimes() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-registrations.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let typing = e1647::typing::check_types(&elaborated);
    assert!(typing.is_empty(), "{typing:?}");
    let mut signals = e1647::hdl::InjectedSignals::new();
    signals
        .at("top.clock", 0, 0)
        .at("top.clock", 2, 1)
        .at("top.clock", 3, 0)
        .at("top.clock", 4, 1)
        .at("top.clock", 6, 0)
        .at("top.clock", 7, 1);
    let result = e1647::interp::run_with_signals(&elaborated, 1, signals);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(result.output, "edge 2\nrule 2\nedge 2\nrule 2\n");
    let group = |ty: &str, group: &str| {
        result
            .coverage
            .iter()
            .find(|entry| entry.type_name == ty)
            .unwrap()
            .groups
            .iter()
            .find(|entry| entry.name == group)
            .unwrap()
    };
    assert_eq!(group("probe_u", "base_tick").samples, 2);
    let covered = group("active probe_u", "edge$");
    assert_eq!(covered.unit_instance.as_deref(), Some("sys.probe"));
    assert_eq!(covered.samples, 2);
    assert_eq!(
        covered.items[0]
            .buckets
            .iter()
            .find(|bucket| bucket.lo == 2)
            .unwrap()
            .hits,
        2
    );
}

#[test]
fn subtype_hdl_trigger_restarts_its_edge_baseline() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-hdl.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(&path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let mut signals = e1647::hdl::InjectedSignals::new();
    signals
        .at("top.clock", 0, 0)
        .at("top.clock", 1, 1)
        .at("top.clock", 2, 0)
        .at("top.clock", 3, 1)
        .at("top.clock", 5, 0)
        .at("top.clock", 6, 1);
    let result = e1647::interp::run_with_signals(&elaborated, 1, signals);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(
        result.output,
        fs::read_to_string(path.with_extension("out")).unwrap()
    );
}

#[test]
fn failed_subtype_generation_preserves_the_previous_value() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-rollback.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "13\n");
    assert_eq!(result.diagnostics.len(), 2, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(result.diagnostics[0].message.contains("alpha packet_s"));
    assert_eq!(result.diagnostics[1].code, "E0413");
    assert!(result.diagnostics[1].message.contains("alpha_only"));
}

#[test]
fn failed_joint_subtype_generation_restores_shared_and_sibling_fields() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-sibling-rollback.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "44 12 13\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
}

#[test]
fn incompatible_coupled_siblings_restore_the_previous_assignment() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-coupled-unsat.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "47 7 0\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn whole_object_retries_reseed_the_joint_sibling_solve() {
    // GEN-20: before per-solve seeds, seeds 1, 2, 5, 6, 7 and 10 repeated
    // a rejected joint pick on every unit-tree retry and reported E0407.
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-joint-retry-seeds.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let typing = e1647::typing::check_types(&elaborated);
    assert!(typing.is_empty(), "{typing:?}");
    let mut solvers = vec![e1647::solve::Solver::Auto, e1647::solve::Solver::Enumerate];
    if cfg!(feature = "solver-pumpkin") {
        solvers.push(e1647::solve::Solver::Pumpkin);
    }
    for solver in solvers {
        for seed in 1..=16 {
            let result = e1647::interp::run_with_solver(&elaborated, seed, &solver);
            assert_eq!(
                result.output, "11 11 12 11\n",
                "{solver:?} seed {seed}: {:?}",
                result.diagnostics
            );
            assert!(
                result.diagnostics.is_empty(),
                "{solver:?} seed {seed}: {:?}",
                result.diagnostics
            );
        }
    }
}

#[test]
fn joint_sibling_solve_defers_child_unit_constraints() {
    // GEN-21: before the deferral, the child-unit conjuncts made the joint
    // solve decline, and the per-view fallback reported E0407 for
    // 'alpha top_u' on every seed.
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/execution-integration");
    let load = |name: &str| {
        let source = fs::read_to_string(directory.join(name)).unwrap();
        let parsed = e1647::parser::parse(&source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        assert!(
            elaborated.diagnostics.is_empty(),
            "{:?}",
            elaborated.diagnostics
        );
        let typing = e1647::typing::check_types(&elaborated);
        assert!(typing.is_empty(), "{typing:?}");
        elaborated
    };
    let solved = load("dynamic-when-joint-child-unit.e");
    let unsat = load("dynamic-when-joint-child-unit-unsat.e");
    let mut solvers = vec![e1647::solve::Solver::Auto, e1647::solve::Solver::Enumerate];
    if cfg!(feature = "solver-pumpkin") {
        solvers.push(e1647::solve::Solver::Pumpkin);
    }
    for solver in solvers {
        for seed in 1..=8 {
            let result = e1647::interp::run_with_solver(&solved, seed, &solver);
            assert_eq!(
                result.output, "47 7 0 48 50\n",
                "{solver:?} seed {seed}: {:?}",
                result.diagnostics
            );
            assert!(
                result.diagnostics.is_empty(),
                "{solver:?} seed {seed}: {:?}",
                result.diagnostics
            );
            // The implicit gen reports its failure in the run output.
            let result = e1647::interp::run_with_solver(&unsat, seed, &solver);
            assert_eq!(
                result.output,
                "implicit gen: 9:1: error[E0407]: the constraints of active when subtypes of 'top_u' are unsatisfiable\n",
                "{solver:?} seed {seed}: {:?}",
                result.diagnostics
            );
        }
    }
}

#[test]
fn nested_view_keeps_make_the_joint_sibling_problem_unsat() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-nested-sibling-keeps-unsat.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let typing = e1647::typing::check_types(&elaborated);
    assert!(typing.is_empty(), "{typing:?}");
    for seed in 1..=4 {
        let result = e1647::interp::run(&elaborated, seed);
        let lines: Vec<_> = result.output.lines().collect();
        assert_eq!(lines.len(), 2, "{}", result.output);
        assert_eq!(
            lines[0], lines[1],
            "the failed gen keeps the previous values"
        );
        assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
        assert_eq!(result.diagnostics[0].code, "E0407");
        assert!(
            result.diagnostics[0]
                .message
                .contains("active when subtypes of 'packet_s'"),
            "{}",
            result.diagnostics[0].message
        );
    }
}

#[test]
fn explicit_gen_cannot_bypass_an_active_when_view_constraint() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-enclosing-constraints-unsat.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let typing = e1647::typing::check_types(&elaborated);
    assert!(typing.is_empty(), "{typing:?}");
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
}

#[test]
fn sibling_view_struct_fields_keep_their_own_enclosing_constraints() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-enclosing-view-fields.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let typing = e1647::typing::check_types(&elaborated);
    assert!(typing.is_empty(), "{typing:?}");
    let result = e1647::interp::run(&elaborated, 1);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(result.output, "x 3\ny 5\n".repeat(3));
}

#[test]
fn empty_joint_sibling_ranges_restore_previous_values_and_ranges() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-sibling-ranges-unsat.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "46 6 2\n[7] [2]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn empty_inherited_sibling_range_restores_the_previous_value_and_range() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-inherited-range-unsat.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "9 [6..10]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn incompatible_sibling_list_lengths_restore_previous_lists() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-list-lengths-unsat.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "5 5 6\n7 11\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn conflicting_sibling_list_elements_restore_lists_and_shared_value() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-list-elements-unsat.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "9 [3] [4, 3]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn impossible_computed_index_and_conflicting_values_restore_generation_state() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-computed-index-unsat.e");
    let source = fs::read_to_string(path).unwrap();
    let conflicting_values = source.replace("packet.offset = 1;", "packet.minimum = 6;");
    for (case, source) in [
        ("impossible index", source.as_str()),
        ("conflicting values", conflicting_values.as_str()),
    ] {
        let parsed = e1647::parser::parse(source);
        assert!(
            parsed.diagnostics.is_empty(),
            "{case}: {:?}",
            parsed.diagnostics
        );
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        assert!(
            elaborated.diagnostics.is_empty(),
            "{case}: {:?}",
            elaborated.diagnostics
        );
        let result = e1647::interp::run(&elaborated, 1);
        assert_eq!(result.output, "9 [3, 4] [2, 6]\n", "{case}");
        assert_eq!(
            result.diagnostics.len(),
            1,
            "{case}: {:?}",
            result.diagnostics
        );
        assert_eq!(result.diagnostics[0].code, "E0407", "{case}");
        assert!(
            result.diagnostics[0]
                .message
                .contains("active when subtypes"),
            "{case}"
        );
    }
}

#[test]
fn generated_index_without_a_valid_slot_preserves_previous_values() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-generated-index-unsat.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "9 0 [3, 4] [6]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn negative_generated_index_preserves_previous_values() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-generated-signed-index-unsat.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "9 -2 [3, 4] [6]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn enabled_conditional_index_conflict_preserves_previous_values() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-conditional-index-unsat.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "9 0 [3, 4] [6]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn generated_index_offset_conflict_preserves_previous_values() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-generated-index-offset-unsat.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "9 0 [3, 4, 2] [6]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn changed_fixed_offset_conflict_preserves_previous_values() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "tests/fixtures/execution-integration/dynamic-when-generated-index-fixed-offset-unsat.e",
    );
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "9 0 [3, 4, 2] [6]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn generated_index_sum_conflict_preserves_previous_values() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-generated-index-sum-unsat.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "9 0 0 [3, 4, 2] [6]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn generated_index_difference_conflict_preserves_previous_values() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "tests/fixtures/execution-integration/dynamic-when-generated-index-difference-unsat.e",
    );
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "9 0 1 [3, 4] [6]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn generated_index_fixed_difference_conflict_preserves_previous_values() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "tests/fixtures/execution-integration/dynamic-when-generated-index-fixed-difference-unsat.e",
    );
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "9 0 2 [3, 4] [6]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn generated_index_fixed_list_conflict_preserves_previous_values() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "tests/fixtures/execution-integration/dynamic-when-generated-index-fixed-list-unsat.e",
    );
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "9 0 [3, 4] [6]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn generated_index_shifted_difference_conflict_preserves_previous_values() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "tests/fixtures/execution-integration/dynamic-when-generated-index-shifted-difference-unsat.e",
    );
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "9 0 1 3 [3, 4] [6]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn multiple_fixed_offsets_use_the_joint_solver_and_preserve_state_on_failure() {
    use e1647::solve::{Problem, SolveOutcome, Solver, SolverBackend};
    use std::cell::Cell;

    #[derive(Default)]
    struct TrackedSolver {
        joint_index_calls: Cell<usize>,
    }

    impl SolverBackend for TrackedSolver {
        fn solve(&self, problem: &Problem, seed: u64) -> SolveOutcome {
            if problem.vars.iter().any(|var| {
                var.name.contains("items[")
                    && var.name.contains("pick")
                    && var.name.contains("offset")
            }) {
                self.joint_index_calls.update(|count| count + 1);
            }
            Solver::Auto.solve(problem, seed)
        }
    }

    let run = |source| {
        let parsed = e1647::parser::parse(source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        assert!(
            elaborated.diagnostics.is_empty(),
            "{:?}",
            elaborated.diagnostics
        );
        let solver = TrackedSolver::default();
        let result = e1647::interp::run_with_solver(&elaborated, 1, &solver);
        assert_eq!(solver.joint_index_calls.get(), 2);
        result
    };
    let result = run(include_str!(
        "fixtures/execution-integration/dynamic-when-index-multiple-offsets.e"
    ));
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(
        result.output,
        include_str!("fixtures/execution-integration/dynamic-when-index-multiple-offsets.out")
    );

    let result = run(include_str!(
        "fixtures/execution-integration/dynamic-when-index-multiple-offsets-unsat.e"
    ));
    assert_eq!(result.output, "9 0 1 5 1 [3, 4, 6] [6]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn three_generated_index_operands_conflict_preserves_previous_values() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "tests/fixtures/execution-integration/dynamic-when-three-generated-index-operands-unsat.e",
    );
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "9 0 0 0 [3, 4, 2, 1] [6]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn generated_index_stride_conflict_preserves_previous_values() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-generated-index-stride-unsat.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "9 0 3 [3, 4, 2, 1] [6]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn generated_index_sum_with_fixed_offset_conflict_preserves_previous_values() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/dynamic-when-generated-index-sum-fixed-offset-unsat.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "9 0 0 [3, 4, 2, 7] [6]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn cli_reproduces_complete_generated_objects_for_the_same_seed() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/seeded-objects.e");
    let run = |seed: u64| {
        let result = Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg("run")
            .arg(&path)
            .args(["--seed", &seed.to_string()])
            .output()
            .expect("CLI starts");
        assert!(result.status.success(), "seed {seed}: {result:?}");
        assert!(result.stderr.is_empty(), "seed {seed}: {result:?}");
        String::from_utf8(result.stdout).unwrap()
    };

    use std::collections::BTreeSet;
    let mut snapshots = BTreeSet::new();
    for seed in [0, 1, 42, u64::MAX] {
        let output = run(seed);
        assert_eq!(output, run(seed), "seed {seed}");
        let objects: Vec<_> = output.lines().collect();
        assert_eq!(objects.len(), 3, "seed {seed}: {output}");
        assert_eq!(
            objects.iter().copied().collect::<BTreeSet<_>>().len(),
            3,
            "seed {seed}: {output}"
        );
        for object in objects {
            assert!(
                object.starts_with("seeded_sample_s{serial_number: "),
                "{object}"
            );
            assert!(object.contains("nested: seeded_nested_s{"), "{object}");
            let (_, digits) = object
                .split_once("digits: [")
                .expect("generated scalar list");
            let (digits, _) = digits.split_once(']').expect("complete scalar list");
            assert_eq!(digits.split(", ").count(), 3, "{object}");
            let (_, batch) = object
                .split_once("batch: [")
                .expect("generated struct list");
            assert_eq!(batch.matches("seeded_leaf_s{").count(), 2, "{object}");
            let codes: Vec<_> = object.split("seeded_leaf_s{code: ").skip(1).collect();
            assert_eq!(codes.len(), 3, "{object}");
            for leaf in codes {
                let (code, _) = leaf.split_once('}').expect("complete leaf struct");
                assert!((12..=19).contains(&code.parse::<u8>().unwrap()), "{object}");
            }
        }
        snapshots.insert(output);
    }
    assert_eq!(
        snapshots.len(),
        4,
        "each tested seed should vary the generated data"
    );
}

#[test]
fn cli_selects_each_available_constraint_solver() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/solver-selection.e");
    let run = |options: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg("run")
            .arg(&path)
            .args(["--seed", "3"])
            .args(options)
            .output()
            .expect("CLI starts")
    };
    let enumerated = run(&["--solver", "enumerate"]);
    assert!(enumerated.status.success(), "{enumerated:?}");
    assert_eq!(enumerated.stdout, b"15\n");
    let automatic = run(&["--solver=auto"]);
    assert!(automatic.status.success(), "{automatic:?}");
    assert_eq!(automatic, run(&[]));

    let pumpkin = run(&["--solver=pumpkin"]);
    if cfg!(feature = "solver-pumpkin") {
        assert_eq!(pumpkin, automatic);
    } else {
        assert!(!pumpkin.status.success());
        assert!(String::from_utf8_lossy(&pumpkin.stderr).contains("requires the solver-pumpkin"));
    }
    let invalid = run(&["--solver=missing"]);
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("invalid solver 'missing'"));
}

#[test]
fn library_generation_accepts_an_external_solver_backend() {
    use e1647::solve::{Problem, SolveOutcome, SolverBackend};

    struct FixedSolver;
    impl SolverBackend for FixedSolver {
        fn solve(&self, problem: &Problem, seed: u64) -> SolveOutcome {
            assert_eq!(seed, 3);
            assert_eq!(problem.vars.len(), 1);
            assert_eq!(problem.vars[0].name, "code");
            SolveOutcome::Solved(vec![18])
        }
    }

    let parsed = e1647::parser::parse(include_str!(
        "fixtures/execution-integration/solver-selection.e"
    ));
    assert!(parsed.diagnostics.is_empty());
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(elaborated.diagnostics.is_empty());
    let result = e1647::interp::run_with_solver(&elaborated, 3, &FixedSolver);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(result.output, "18\n");
}

#[test]
fn unsupported_constraint_reaches_the_solver_only_as_a_checked_partial_problem() {
    use e1647::solve::{BoolNode, Problem, SolveOutcome, SolverBackend};

    // GEN-16: the translatable `keep b in [1 .. 3]` goes to the solver on
    // its own, never the division constraint or the unsigned comparison.
    // The rejection sampler still checks every constraint, so a value the
    // solver offers for `b` that the full constraint list rejects (here
    // `b == 3` with `a + b == 3 && a / b == 2`) is redrawn.
    struct PartialSolver(std::cell::Cell<u64>);
    impl SolverBackend for PartialSolver {
        fn solve(&self, problem: &Problem, _: u64) -> SolveOutcome {
            assert_eq!(problem.vars.len(), 1, "{problem:?}");
            assert_eq!(problem.vars[0].name, "b");
            assert!(
                problem
                    .constraints
                    .iter()
                    .all(|node| matches!(node, BoolNode::All(_) | BoolNode::Atom(_))),
                "{problem:?}"
            );
            let call = self.0.get();
            self.0.set(call + 1);
            SolveOutcome::Solved(vec![i128::from(call % 3) + 1])
        }
    }

    let parsed = e1647::parser::parse(include_str!(
        "fixtures/execution-integration/constraint-fallback.e"
    ));
    assert!(parsed.diagnostics.is_empty());
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(elaborated.diagnostics.is_empty());
    let result = e1647::interp::run_with_solver(&elaborated, 0, &PartialSolver(Default::default()));
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(
        result.output,
        include_str!("fixtures/execution-integration/constraint-fallback.out")
    );
}

#[test]
fn suspended_helpers_preserve_coverage_unit_owners() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/coverage-owners.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty());
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(elaborated.diagnostics.is_empty());
    let result = e1647::interp::run(&elaborated, 1);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    let mut owners = Vec::new();
    for coverage in &result.coverage {
        for group in &coverage.groups {
            if coverage.type_name != "channel_u" {
                continue;
            }
            owners.push(group.unit_instance.clone().expect("per-unit owner"));
            assert_eq!(group.samples, 2);
            assert_eq!(group.grade(), Some(1.0));
            assert_eq!(group.items.len(), 1);
            let hits: Vec<_> = group.items[0]
                .buckets
                .iter()
                .map(|bucket| bucket.hits)
                .collect();
            assert_eq!(hits, [1, 1]);
        }
    }
    owners.sort();
    assert_eq!(owners, ["sys.a", "sys.b"]);
}

#[test]
fn root_event_aliases_sample_coverage_once_per_emit() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/execution-integration/root-events.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
    assert!(parsed.diagnostics.is_empty());
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(elaborated.diagnostics.is_empty());
    let result = e1647::interp::run(&elaborated, 1);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    let groups: Vec<_> = result
        .coverage
        .iter()
        .filter(|entry| entry.type_name == "sys")
        .flat_map(|entry| &entry.groups)
        .collect();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].samples, 4);
    let hits: Vec<_> = groups[0].items[0]
        .buckets
        .iter()
        .map(|bucket| bucket.hits)
        .collect();
    assert_eq!(hits, [4, 0]);
}

#[test]
fn signed_index_arithmetic_and_sequence_keeping_reject_impossible_constraints() {
    for (name, expected_output) in [
        ("signed-index-arithmetic", Some("-1 9 [3, 4] [6]\n")),
        ("sequence-item-keeping", None),
    ] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
            "tests/fixtures/execution-integration/{name}-unsat.e"
        ));
        let parsed = e1647::parser::parse(&fs::read_to_string(path).unwrap());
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
        if let Some(output) = expected_output {
            assert_eq!(
                result.diagnostics.len(),
                1,
                "{name}: {:?}",
                result.diagnostics
            );
            assert_eq!(result.diagnostics[0].code, "E0407", "{name}");
            assert_eq!(result.output, output, "{name}");
        } else {
            assert!(result.output.contains("error[E0407]"), "{}", result.output);
            assert!(result.output.ends_with("\n0\n"), "{}", result.output);
        }
    }
}

#[test]
fn bare_static_calls_check_inherited_argument_and_result_types() {
    let parsed = e1647::parser::parse(
        r#"
        struct base_s {
            static add(n: uint): uint is { return n; };
        };
        struct derived_s like base_s {
            static bad_argument(): uint is { return add("wrong"); };
            static bad_result(): bool is { return add(1); };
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
    assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code == "E0220")
    );
}

#[test]
fn compound_fixed_guards_require_list_bounds_only_when_enabled() {
    let parsed = e1647::parser::parse(include_str!(
        "fixtures/execution-integration/dynamic-when-compound-guard-unsat.e"
    ));
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert_eq!(result.output, "5 1 [] [7]\n9 1 [3, 4] [6]\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0407");
    assert!(
        result.diagnostics[0]
            .message
            .contains("active when subtypes")
    );
}

#[test]
fn generated_guard_conflict_preserves_both_lists_and_scalar_values() {
    let parsed = e1647::parser::parse(include_str!(
        "fixtures/execution-integration/dynamic-when-generated-guard-unsat.e"
    ));
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );

    // Both branch orders need to prove the disabled and enabled cases.
    for seed in [0, 1] {
        let result = e1647::interp::run(&elaborated, seed);
        assert_eq!(result.output, "9 FALSE 0 [3, 4] [2]\n");
        assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
        assert_eq!(result.diagnostics[0].code, "E0407");
        assert!(
            result.diagnostics[0]
                .message
                .contains("active when subtypes")
        );
    }
}
