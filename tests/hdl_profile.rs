use std::{fs, path::Path};

/// The frontend half is portable. Real backend/profile evidence comes from
/// scripts/qualify_hdl.py; these declarations alone do not prove simulation.
#[test]
fn hdl_profile_frontend_fixtures() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/hdl-profile");
    let mut files: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "e"))
        .collect();
    files.sort();
    assert_eq!(files.len(), 11);
    for path in files {
        let parsed = e1647::parser::parse(&fs::read_to_string(&path).unwrap());
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        let mut diagnostics = parsed.diagnostics;
        diagnostics.extend(elaborated.diagnostics.clone());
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
            "{path:?}"
        );
    }
}

/// TMP-08: the injected-history twin of the live `sim-triggers` profile
/// case. The fixture runs with its `hdl_load` removed, so its drives land
/// in the injected history instead of a session; the simulated counter is
/// injected per sampling point (it rises with the `clk` drives of steps 2
/// and 4). Both halves must print the same `.out`; the live half runs only
/// in the CI qualification job (scripts/qualify_hdl.py).
#[test]
fn sim_trigger_profile_matches_its_injected_history() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/hdl-profile");
    let source: String = fs::read_to_string(root.join("sim-triggers.e"))
        .unwrap()
        .lines()
        .filter(|line| !line.contains("hdl_load("))
        .map(|line| format!("{line}\n"))
        .collect();
    let parsed = e1647::parser::parse(&source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let mut signals = e1647::hdl::InjectedSignals::new();
    for (cycle, count) in [(1, 0), (2, 1), (3, 1), (4, 2), (5, 2)] {
        signals.at("sim_triggers.count", cycle, count);
    }
    let result = e1647::interp::run_with_signals(&elaborated, 1, signals);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(
        result.output,
        fs::read_to_string(root.join("sim-triggers.out")).unwrap()
    );
}

/// HDL-02: the injected-history twin of the live `sync` profile case. The
/// counter the free-running HDL clock drives is injected per e cycle.
#[test]
fn sync_profile_matches_its_injected_history() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/hdl-profile");
    let source: String = fs::read_to_string(root.join("sync.e"))
        .unwrap()
        .lines()
        .filter(|line| !line.contains("hdl_load("))
        .map(|line| format!("{line}\n"))
        .collect();
    let parsed = e1647::parser::parse(&source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    let mut signals = e1647::hdl::InjectedSignals::new();
    for (cycle, count) in [(1, 0), (2, 1), (3, 2), (4, 3)] {
        signals.at("sync_profile.count", cycle, count);
    }
    let result = e1647::interp::run_with_signals(&elaborated, 1, signals);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(
        result.output,
        fs::read_to_string(root.join("sync.out")).unwrap()
    );
}

/// HDL-03: the injected-history twin of the live `vector` profile case.
/// The simulated signals are injected as packed vectors: a 4-bit signal
/// with X/Z bits and a 64-bit signal that the e code overwrites with an
/// MVL vector. Both halves must print the same `.out`; the live half runs
/// only in the CI qualification job (scripts/qualify_hdl.py).
#[test]
fn vector_profile_matches_its_injected_history() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/hdl-profile");
    let source: String = fs::read_to_string(root.join("vector.e"))
        .unwrap()
        .lines()
        .filter(|line| !line.contains("hdl_load("))
        .map(|line| format!("{line}\n"))
        .collect();
    let parsed = e1647::parser::parse(&source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let mut signals = e1647::hdl::InjectedSignals::new();
    signals.at_vector(
        "profile.unknown_bits",
        0,
        e1647::hdl::parse_vector_digits("xz01").unwrap(),
    );
    signals.at_vector(
        "profile.wide",
        0,
        e1647::hdl::parse_vector_digits(&"0".repeat(64)).unwrap(),
    );
    let result = e1647::interp::run_with_signals(&elaborated, 1, signals);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(
        result.output,
        fs::read_to_string(root.join("vector.out")).unwrap()
    );
}

/// HDL-03: the injected-history twin of the live `port-write` profile case.
/// The signals wider than the port's plain integer path are declared with
/// zero vectors; the writes and reads then follow the live rules.
#[test]
fn port_write_profile_matches_its_injected_history() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/hdl-profile");
    let source: String = fs::read_to_string(root.join("port-write.e"))
        .unwrap()
        .lines()
        .filter(|line| !line.contains("hdl_load("))
        .map(|line| format!("{line}\n"))
        .collect();
    let parsed = e1647::parser::parse(&source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let mut signals = e1647::hdl::InjectedSignals::new();
    for (path, width) in [("word", 32), ("wide", 64), ("offset", 40)] {
        signals.at_vector(
            &format!("port_write.{path}"),
            0,
            e1647::hdl::parse_vector_digits(&"0".repeat(width)).unwrap(),
        );
    }
    let result = e1647::interp::run_with_signals(&elaborated, 1, signals);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(
        result.output,
        fs::read_to_string(root.join("port-write.out")).unwrap()
    );
}
