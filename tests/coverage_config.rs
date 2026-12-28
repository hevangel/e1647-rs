use std::{fs, path::Path, process::Command};

#[test]
fn runtime_configuration_fixtures() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/coverage-config");
    let mut paths: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "e"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty());
    for path in paths {
        let parsed = e1647::parser::parse(&fs::read_to_string(&path).unwrap());
        assert!(
            parsed.diagnostics.is_empty(),
            "{path:?}: {:?}",
            parsed.diagnostics
        );
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        assert!(
            elaborated.diagnostics.is_empty(),
            "{path:?}: {:?}",
            elaborated.diagnostics
        );
        let result = e1647::interp::run(&elaborated, 1);
        let diagnostics = if result.diagnostics.is_empty() {
            "OK\n".to_owned()
        } else {
            result
                .diagnostics
                .iter()
                .map(|diagnostic| format!("{}\n", diagnostic.render()))
                .collect()
        };
        assert_eq!(
            diagnostics,
            fs::read_to_string(path.with_extension("expected")).unwrap(),
            "{path:?}"
        );
        assert_eq!(
            result.output,
            fs::read_to_string(path.with_extension("out")).unwrap(),
            "{path:?}"
        );
        let mut coverage = String::new();
        for entry in &result.coverage {
            for group in &entry.groups {
                coverage.push_str(&format!(
                    "{}.{} samples={}\n",
                    entry.type_name, group.name, group.samples
                ));
                for item in &group.items {
                    let hits: Vec<_> = item
                        .buckets
                        .iter()
                        .map(|bucket| bucket.hits.to_string())
                        .collect();
                    coverage.push_str(&format!(
                        "{} hits=[{}] ungradeable={}\n",
                        item.name,
                        hits.join(","),
                        item.ungradeable_hits
                    ));
                }
            }
        }
        assert_eq!(
            coverage,
            fs::read_to_string(path.with_extension("coverage")).unwrap(),
            "{path:?}"
        );
    }
}

fn run_config(source: &str) -> e1647::interp::RunResult {
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    e1647::interp::run(&elaborated, 1)
}

#[test]
fn run_result_reports_accepted_runtime_configuration() {
    use e1647::interp::{PrintRadix, RuntimeConfig};
    let untouched = run_config("extend sys { run() is also { out(1); }; };");
    assert_eq!(untouched.runtime_config, RuntimeConfig::default());
    assert!(!untouched.runtime_config.cover.mode);

    let accepted = run_config(
        "extend sys { run() is also {
            set_config(memory, gc_threshold, 100M);
            set_config_max(memory, gc_threshold, 1K);
            set_config(print, radix, bin);
            set_config(cover, mode, normal, at_least, 3);
        }; };",
    );
    assert!(
        accepted.diagnostics.is_empty(),
        "{:?}",
        accepted.diagnostics
    );
    let config = accepted.runtime_config;
    assert_eq!(config.memory_gc_threshold, Some(100 * 1024 * 1024));
    assert_eq!(config.print_radix, PrintRadix::Bin);
    assert!(config.cover.mode);
    assert_eq!(config.cover.at_least, 3);

    // set_config_max raises the threshold; set_config may lower it.
    let raised = run_config(
        "extend sys { run() is also {
            set_config(memory, gc_threshold, 10);
            set_config_max(memory, gc_threshold, 20);
            set_config_max(memory, gc_threshold, 5);
        }; };",
    );
    assert_eq!(raised.runtime_config.memory_gc_threshold, Some(20));
    let lowered = run_config(
        "extend sys { run() is also {
            set_config(memory, gc_threshold, 20);
            set_config(memory, gc_threshold, 5);
        }; };",
    );
    assert_eq!(lowered.runtime_config.memory_gc_threshold, Some(5));

    // A rejected pair commits none of the call's earlier pairs.
    for call in [
        "set_config(memory, gc_threshold, 7, gc_threshold, FALSE)",
        "set_config(print, radix, hex, unknown, 1)",
        "set_config(print, radix, hex, radix, 3)",
    ] {
        let rejected = run_config(&format!("extend sys {{ run() is also {{ {call}; }}; }};"));
        assert_eq!(
            rejected.diagnostics.len(),
            1,
            "{call}: {:?}",
            rejected.diagnostics
        );
        assert_eq!(rejected.runtime_config, RuntimeConfig::default(), "{call}");
    }
}

#[test]
fn cli_requires_explicit_coverage_enablement() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/coverage-config");
    let disabled = Command::new(env!("CARGO_BIN_EXE_e1647"))
        .args(["run", "--coverage", "--seed", "1"])
        .arg(fixtures.join("default-off.e"))
        .output()
        .unwrap();
    assert!(disabled.status.success(), "{:?}", disabled);
    assert!(!String::from_utf8_lossy(&disabled.stdout).contains("coverage for sys:"));
    let enabled = Command::new(env!("CARGO_BIN_EXE_e1647"))
        .args(["run", "--coverage", "--seed", "1"])
        .arg(fixtures.join("pause.e"))
        .output()
        .unwrap();
    assert!(enabled.status.success(), "{:?}", enabled);
    assert!(String::from_utf8_lossy(&enabled.stdout).contains("coverage for sys:"));
}
