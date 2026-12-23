use std::{fs, path::Path};

/// An E0407 line reduced to its code and the type it names: the solver
/// backends word the same failure differently ("unsatisfiable" from a
/// backend solve, "no solution found" from rejection sampling).
fn normalize(output: &str) -> String {
    output
        .lines()
        .map(|line| match line.split_once("error[E0407]: ") {
            Some((head, message)) => {
                let named = message.split('\'').nth(1).unwrap_or_default();
                format!("{head}error[E0407]: '{named}'\n")
            }
            None => format!("{line}\n"),
        })
        .collect()
}

/// GEN-13/GEN-17 unit-generation fixtures (`tests/fixtures/unit-gen/`,
/// including child units of `when` subtypes and enumerated rebased
/// values).
#[test]
fn unit_generation_fixtures() {
    run_fixtures("tests/fixtures/unit-gen");
}

/// GEN-17 fixtures for the other instantiated objects
/// (`tests/fixtures/object-gen/`): the started MAIN sequence and
/// `is inline` struct fields.
#[test]
fn object_generation_fixtures() {
    run_fixtures("tests/fixtures/object-gen");
}

/// GEN-24 fixtures (`tests/fixtures/unit-gen-diag/`): a generation that
/// fails while a view is reactivated returns E0407 from the assignment.
/// Each fixture type-checks clean; its run diagnostics (E0407 reduced to
/// the type it names) must match `.expected` and its output `.out`.
#[test]
fn unit_generation_diagnostic_fixtures() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unit-gen-diag");
    let mut paths: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "e"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty());
    for path in paths {
        let parsed = e1647::parser::parse(&fs::read_to_string(&path).unwrap());
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        let mut diagnostics = parsed.diagnostics;
        diagnostics.extend(elaborated.diagnostics.iter().cloned());
        diagnostics.extend(e1647::typing::check_types(&elaborated));
        assert!(
            diagnostics.is_empty(),
            "{}: {diagnostics:?}",
            path.display()
        );
        let expected = fs::read_to_string(path.with_extension("expected")).unwrap();
        let output = fs::read_to_string(path.with_extension("out")).unwrap();
        for seed in 1..=4 {
            let run = e1647::interp::run(&elaborated, seed);
            let rendered: String = run
                .diagnostics
                .iter()
                .map(|diagnostic| format!("{}\n", diagnostic.render()))
                .collect();
            assert_eq!(
                normalize(&rendered),
                expected,
                "{} seed {seed}",
                path.display()
            );
            assert_eq!(run.output, output, "{} seed {seed}", path.display());
        }
    }
}

/// Every `<dir>/*.e` parses, elaborates and type-checks cleanly, then
/// runs with no run diagnostics and the output of its `.out` file under
/// several seeds (the outputs are fixed by the constraints, not by the
/// seed).
fn run_fixtures(dir: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
    let mut paths: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "e"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no fixtures in {dir}");
    for path in paths {
        let source = fs::read_to_string(&path).unwrap();
        let parsed = e1647::parser::parse(&source);
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        let mut diagnostics = parsed.diagnostics;
        diagnostics.extend(elaborated.diagnostics.iter().cloned());
        diagnostics.extend(e1647::typing::check_types(&elaborated));
        assert!(
            diagnostics.is_empty(),
            "{}: {:?}",
            path.display(),
            diagnostics
        );
        let expected = fs::read_to_string(path.with_extension("out")).unwrap();
        for seed in 1..=4 {
            let run = e1647::interp::run(&elaborated, seed);
            assert!(
                run.diagnostics.is_empty(),
                "{} seed {seed}: {:?}",
                path.display(),
                run.diagnostics
            );
            assert_eq!(
                normalize(&run.output),
                expected,
                "{} seed {seed}",
                path.display()
            );
        }
    }
}

/// A unit reference (a unit-typed field without `is instance`) is not a
/// unit instance of the tree, so generation does not reach it.
#[test]
fn unit_references_are_not_generated() {
    let source = "unit lane_u {\n    width: uint;\n    keep width == 5;\n};\n\
                  extend sys {\n    lane: lane_u is instance;\n    peer: lane_u;\n    \
                  run() is also { out(lane.width, \" \", peer.width, \"\\n\"); };\n};\n";
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    let run = e1647::interp::run(&elaborated, 1);
    assert!(run.diagnostics.is_empty(), "{:?}", run.diagnostics);
    assert_eq!(run.output, "5 0\n");
}

/// GEN-18: `is inline` marks a struct field; on a unit-typed field it
/// is E0230, and on a struct-typed field it stays legal.
#[test]
fn inline_unit_field_is_rejected() {
    let source = "unit lane_u {\n    width: uint;\n};\nstruct pkt_s {\n    len: uint;\n};\n\
                  extend sys {\n    lane: lane_u is inline;\n    pkt: pkt_s is inline;\n};\n";
    let parsed = e1647::parser::parse(source);
    let codes: Vec<_> = parsed
        .diagnostics
        .iter()
        .map(|d| (d.code, d.message.clone()))
        .collect();
    assert_eq!(codes.len(), 1, "{codes:?}");
    assert_eq!(codes[0].0, "E0230");
    assert!(codes[0].1.contains("lane"), "{codes:?}");
}
